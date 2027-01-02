#!/usr/bin/env python3
"""Exercise OMCI daemon identity configuration and LuCI compatibility options.

The daemon is now Rust; the identity compatibility matrix (defaults, the two
independent switches, rejection of malformed values, oversized fields and the
C/Rust `struct omci_identity` layout) runs as the `tyfza1-omcid` crate's
`omci_compatibility*` unit tests.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--cargo', default=os.environ.get('TYFZA1_CARGO') or shutil.which('cargo') or 'cargo')
args = parser.parse_args()

env = dict(os.environ, TYFZA1_FIRMWARE_VERSION=(root / 'VERSION').read_text().strip())
subprocess.run([args.cargo, 'test', '--locked', '--manifest-path',
                str(root / 'port/packages/tyfza1-pon-control/Cargo.toml'),
                '-p', 'tyfza1-omcid', '--lib', '--', 'omci_compatibility'],
               check=True, env=env)
print('OMCI compatibility: defaults, independent switches, C/Rust layout passed')

with tempfile.TemporaryDirectory(prefix='omci-compatibility-') as directory:
    work = Path(directory)
    ui = root / 'port/packages/luci-app-tyfza1-pon/htdocs/luci-static/resources/view/network/tyfza1-pon.js'
    (work / 'test.js').write_text(r'''
const assert=require('assert'),fs=require('fs');
const options={};
const section={tab(){},taboption(tab,type,name){
 const o={tab,values:[],dependencies:[],value(v){this.values.push(v);},depends(k,v){this.dependencies.push(v);}};
 options[name]=o;return o;
}};
const form={Flag:1,ListValue:2,Value:3,DummyValue:4,NamedSection:5,
 Map:function(){this.section=()=>section;this.render=()=>Promise.resolve({});}};
const ui={page(){},fold(){},authentication(){}};
const uci={get(){return null;}};
global.L={hasViewPermission:()=>true,url:()=>''};global.E=()=>({});
const view=new Function('view','form','ui','uci','status',fs.readFileSync(process.argv[2],'utf8'))(
 {extend:o=>o},form,ui,uci,{modes:{},callStatus(){},ponCard(){}});
view.render([null,null]).then(()=>{
 assert.deepEqual(options.omcc_version.values,['0xb0','0x86']);
 for(const [name,def] of [['omcc_version','0xb0'],['disable_enhanced_security','0']]){
  assert.equal(options[name].default,def);
  assert.equal(options[name].tab,'advanced');
  assert.equal(options[name].rmempty,false);assert.equal(options[name].retain,true);
  assert.deepEqual(options[name].dependencies,['gpon','xgpon','xgspon']);
 }
 console.log('LuCI compatibility: defaults, allowed versions and ITU-only independent options passed');
});
''')
    subprocess.run(['node', str(work / 'test.js'), str(ui)], check=True)
