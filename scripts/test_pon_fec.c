/* SPDX-License-Identifier: GPL-2.0-or-later */
/* Kernel FEC register sequence against a sysfs model.
 *
 * The user-space Get/Set path that used to be exercised here now lives in
 * port/packages/tyfza1-pon-control/oam (Rust): see the unit test
 * `fec_get_set_follow_successful_hardware_readback` (`cargo test -p tyfza1-oam`).
 */
#include <assert.h>
#include <stdio.h>
#include "rtl9617c-pon-fec.h"

static struct {
 unsigned int regs[0xc000/4];
 enum rtl_pon_mode mode;
 unsigned int writes;
} model;

static unsigned int read_reg(void *ctx, unsigned int reg)
{ (void)ctx; assert(!(reg&3) && reg<sizeof(model.regs)); return model.regs[reg/4]; }
static void write_reg(void *ctx, unsigned int reg, unsigned int value)
{ (void)ctx; assert(!(reg&3) && reg<sizeof(model.regs)); model.regs[reg/4]=value; model.writes++; }
static const struct rtl_dq_io io={NULL,read_reg,write_reg,NULL};

int main(void)
{
 /* All three upstream modes preserve unrelated/RX and scheduler-enable bits. */
 for(unsigned int mode=0;mode<3;mode++){
  model.mode=mode;
  write_reg(NULL,0x810,0xa5a50101);write_reg(NULL,0x8050,0x03000214);write_reg(NULL,0x8054,0x0100c081);
  write_reg(NULL,0x24,0xabcdef21);model.writes=0;
  rtl_pon_fec_set(&io,mode,1);
  if(mode==RTL_PON_EPON_BI10G){
   assert(read_reg(NULL,0x24)==0xabcdef20 && model.writes==1);
   assert(read_reg(NULL,0x810)==0xa5a50101 && read_reg(NULL,0x8050)==0x03000214);
  }else{
   assert(read_reg(NULL,0x810)==0xa5a50103);
   assert(read_reg(NULL,0x8050)==0x03100214 && read_reg(NULL,0x8054)==0x0110c081 && model.writes==3);
  }
  rtl_pon_fec_set(&io,mode,0);
  assert(read_reg(NULL,0x810)==0xa5a50101 && read_reg(NULL,0x8050)==0x03000214);
  assert(read_reg(NULL,0x8054)==0x0100c081 && read_reg(NULL,0x24)==0xabcdef21);
 }
 puts("Native FEC: three modes preserve RX/scheduler bits");
 return 0;
}
