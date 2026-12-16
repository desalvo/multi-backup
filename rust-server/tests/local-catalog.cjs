// Execute only the pure catalog validation code from the delivered browser script.
const assert=require("node:assert/strict"),fs=require("node:fs"),vm=require("node:vm");
const src=fs.readFileSync("rust-server/public/app.js","utf8");
const start=src.indexOf("function localCatalogDigest("),end=src.indexOf("async function localCatalogHash(");
assert(start>=0&&end>start);
const c=vm.createContext({});vm.runInContext(src.slice(start,end),c);
const catalog={schema:1,operation:"cloud-discovery-v1",provider:"box",principal_id:"12",drive_id:null,
  module_sha256:"a".repeat(64),content_hashes_verified:false,remote_modified:false,mount_authorized:false,
  folders:[{id:"34",snapshot_sha256:"b".repeat(64),excluded_unsupported:0,items:[{kind:"file",id:"56",version:"v1",bytes:7,name:"<script>"}]}]};
const model=c.localCatalogRows(catalog);
const out=c.localCatalogSelection(model,"c".repeat(64),new Set([0]));
assert.equal(out.items[0].id,"56");assert.equal(out.items[0].parent_id,"34");
assert.equal(out.mount_authorized,false);assert.equal(out.items[0].name,undefined);
assert.throws(()=>c.localCatalogSelection(model,"bad",new Set([0])));
assert.throws(()=>c.localCatalogSelection(model,"c".repeat(64),new Set([1])));
catalog.mount_authorized=true;assert.throws(()=>c.localCatalogRows(catalog));catalog.mount_authorized=false;
catalog.folders[0].items.push({...catalog.folders[0].items[0]});assert.throws(()=>c.localCatalogRows(catalog));
catalog.folders[0].items.pop();catalog.folders[0].items[0].bytes=Number.MAX_SAFE_INTEGER+1;assert.throws(()=>c.localCatalogRows(catalog));
console.log("Local catalog validation and selection tests passed");
