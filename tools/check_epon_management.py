#!/usr/bin/env python3
"""Check retained Holdover/local TX controls and refuse OAM reboot/TX operations."""
from pathlib import Path
import re
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
kernel = root / "port/overlay/target/linux/rtl9617c/files-6.18/drivers/net/ethernet/realtek"


def function(text, name):
    start = re.search(r"^.*\b" + name + r"\([^;]*?\)\s*\{", text, re.M).start()
    end = text.index("{", start) + 1
    depth = 1
    while depth:
        depth += (text[end] == "{") - (text[end] == "}")
        end += 1
    return text[start:end] + "\n"


model = r'''
#include <assert.h>
#include <errno.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
typedef uint8_t u8; typedef uint16_t u16; typedef uint32_t u32;
#define BIT(n) (1U << (n))
#define HZ 1000UL
#define MAX_JIFFY_OFFSET 0x7fffffffUL
#define min(a,b) ((a)<(b)?(a):(b))
#define msecs_to_jiffies(v) (v)
#define time_before(a,b) ((long)((a)-(b)) < 0)
#define RTL_PON_EPON_1G 0
#define OFFLINE 0x20e0
#define REGISTER_STATUS 0x2014
#define system_wq NULL
#define container_of(p,t,m) ((t *)((char *)(p)-offsetof(t,m)))
struct work_struct {int unused;};
struct delayed_work {struct work_struct work; bool pending; unsigned long delay;};
#define to_delayed_work(p) container_of(p,struct delayed_work,work)
struct rtl9617c_pon {
 int mode,lock,control_lock,*tx_disable,epon_tx_error,epon_holdover_error;
 unsigned int llid_count; void *mac,*dev;
 bool traffic_enabled,mpcp_enabled; u32 registered;
 u16 epon_tx_action,epon_holdover_ms[32];
 unsigned long epon_tx_until,epon_holdover_start[32];
 uint64_t epon_llid_epoch[32];
 u32 epon_offline_pending,epon_holdover_active,epon_holdover_enabled;
 struct delayed_work epon_tx_work,epon_holdover_work;
};
static unsigned long jiffies;
static bool offline_timeout;
static int gpio_error;
static void mutex_lock(int *p) {assert(!*p);*p=1;}
static void mutex_unlock(int *p) {assert(*p);*p=0;}
static int rtl_pon_mode_is_epon(int mode) {return mode<3;}
static void gpiod_set_value_cansleep(int *p,int v) {*p=v;}
static int gpiod_get_value_cansleep(int *p) {return gpio_error ? gpio_error : *p;}
static u16 get_unaligned_be16(const u8 *p) {return (p[0]<<8)|p[1];}
static uint64_t get_unaligned_be64(const u8 *p) {uint64_t v=0;for(int i=0;i<8;i++)v=(v<<8)|p[i];return v;}
static u32 readl(void *p) {return *(u32 *)p;}
static void rtl_pon_update(void *p,u32 mask,u32 v) {
 *(u32 *)p=(*(u32 *)p&~mask)|v;
 if (!offline_timeout) *(u32 *)((char *)p+REGISTER_STATUS-OFFLINE)&=~v;
}
#define readl_poll_timeout(p,v,condition,delay,timeout) ((v)=readl(p),(condition)?0:-ETIMEDOUT)
static void mod_delayed_work(void *q,struct delayed_work *w,unsigned long delay) {(void)q;w->pending=true;w->delay=delay;}
static void cancel_delayed_work(struct delayed_work *w) {w->pending=false;}
#define dev_err(...) ((void)0)
#define dev_err_ratelimited(...) ((void)0)
'''

kernel_test = r'''
static void test_resync_after_offline_timeout(bool late_ack) {
 u32 regs[0x2100/4]={};
 struct rtl9617c_pon pon={.mac=regs,.mode=1,.llid_count=2,.mpcp_enabled=true,
  .epon_holdover_enabled=3,.epon_holdover_ms={100,500}};
 regs[REGISTER_STATUS/4]=3; regs[0x10/4]=BIT(0); jiffies=1000;
 assert(rtl_mpcp_holdover(&pon,3)==3 && pon.epon_holdover_active==3);
 offline_timeout=true; jiffies+=100;
 assert(rtl_mpcp_holdover(&pon,3)==3 && pon.epon_holdover_error==-ETIMEDOUT);
 assert(regs[OFFLINE/4]==1 && pon.epon_holdover_active==2);
 regs[0x10/4]=BIT(1);
 assert(rtl_mpcp_holdover(&pon,3)==3 && !pon.epon_holdover_active);
 assert(pon.epon_holdover_work.pending && pon.epon_holdover_work.delay==HZ);
 assert(pon.epon_holdover_error==-ETIMEDOUT && regs[OFFLINE/4]==1);
 if (late_ack) regs[REGISTER_STATUS/4]=2;
 offline_timeout=false; jiffies+=HZ;
 assert(rtl_mpcp_holdover(&pon,regs[REGISTER_STATUS/4])==2);
 assert(regs[REGISTER_STATUS/4]==2 && regs[OFFLINE/4]==1);
 assert(!pon.epon_holdover_error && !pon.epon_holdover_work.pending);
}

int main(void) {
 test_resync_after_offline_timeout(false);
 test_resync_after_offline_timeout(true);
 u32 regs[0x2100/4]={}; int gpio=0;
 struct rtl9617c_pon p={.mac=regs,.tx_disable=&gpio,.llid_count=2,
  .traffic_enabled=true,.mpcp_enabled=true,.registered=3,.epon_holdover_enabled=3,
  .epon_holdover_ms={200,600},.epon_llid_epoch={7,8}};
 regs[REGISTER_STATUS/4]=3; regs[0x10/4]=1; jiffies=1000;
 assert(rtl_mpcp_holdover(&p,3)==3 && p.epon_holdover_active==3);
 assert(p.epon_holdover_work.delay==200);
 jiffies=1199; assert(rtl_mpcp_holdover(&p,3)==3);
 regs[0x10/4]=4; assert(rtl_mpcp_holdover(&p,3)==3 && !p.epon_holdover_active && !p.epon_offline_pending);
 regs[0x10/4]=1; jiffies=2000; assert(rtl_mpcp_holdover(&p,3)==3);
 jiffies=2200; assert(rtl_mpcp_holdover(&p,3)==2 && p.epon_holdover_active==2);
 assert(regs[OFFLINE/4]==1 && p.epon_holdover_work.delay==400);
 jiffies=2600; offline_timeout=true;
 assert(rtl_mpcp_holdover(&p,2)==2 && p.epon_holdover_error==-ETIMEDOUT && !p.epon_holdover_active);
 offline_timeout=false; assert(rtl_mpcp_holdover(&p,2)==0);
 p.epon_holdover_ms[0]=0; regs[REGISTER_STATUS/4]=1;
 assert(rtl_mpcp_holdover(&p,1)==0);
 p.epon_holdover_enabled=0; regs[REGISTER_STATUS/4]=2;
 assert(rtl_mpcp_holdover(&p,2)==0);
 u8 command[11]={0,0,0,0,0,0,0,0,7,0,2};
 assert(!rtl_pon_epon_tx_control(&p,command,11) && gpio==1);
 jiffies+=1000; command[10]=5;
 assert(!rtl_pon_epon_tx_control(&p,command,11));
 rtl_epon_tx_work(&p.epon_tx_work.work); /* Already-dispatched older timer. */
 assert(gpio==1 && p.epon_tx_work.delay==5000);
 jiffies+=5000; rtl_epon_tx_work(&p.epon_tx_work.work); assert(gpio==0);
 command[9]=command[10]=255; assert(!rtl_pon_epon_tx_control(&p,command,11));
 jiffies+=100000; rtl_epon_tx_work(&p.epon_tx_work.work); assert(gpio==1);
 command[9]=command[10]=0; p.traffic_enabled=false;
 assert(!rtl_pon_epon_tx_control(&p,command,11) && gpio==1);
 command[8]=6; assert(rtl_pon_epon_tx_control(&p,command,11)==-ESTALE);
 command[8]=7; gpio_error=-EIO;
 assert(rtl_pon_epon_tx_control(&p,command,11)==-EIO);
 puts("Holdover deadlines/recovery/zero/timeout and TX replacement/stale-session/stop/GPIO error passed");
}
'''

with tempfile.TemporaryDirectory(prefix="epon-management-", dir=root / "artifacts") as tmp:
    tmp = Path(tmp)
    epon = (kernel / "rtl9617c-pon-epon.c").read_text()
    mpcp = (kernel / "rtl9617c-pon-mpcp.c").read_text()
    production = "".join(function(epon, name) for name in
                         ("rtl_epon_tx_apply", "rtl_epon_tx_work", "rtl_pon_epon_tx_control"))
    production += function(mpcp, "rtl_mpcp_holdover")
    cfile = tmp / "kernel.c"
    binary = tmp / "kernel"
    cfile.write_text(model + production + kernel_test)
    subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", str(cfile), "-o", str(binary)], check=True)
    subprocess.run([str(binary), str(tmp)], check=True)

# The former bundled pon-backend.c harness is now part of the Rust `tyfza1-oam`
# crate tests (holdover/SLA wire formats and the refused remote controls).
import os, shutil
package = root / "port/packages/tyfza1-pon-control"
cargo = os.environ.get("TYFZA1_CARGO") or shutil.which("cargo") or "cargo"
env = dict(os.environ, TYFZA1_FIRMWARE_VERSION=(root / "VERSION").read_text().strip())
subprocess.run([cargo, "test", "--locked", "--manifest-path", str(package / "Cargo.toml"),
                "-p", "tyfza1-oam", "--lib"], check=True, env=env)
print("Rust tyfza1-oam backend tests passed")
