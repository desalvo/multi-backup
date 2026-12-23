# Read only XML, never apply it to a host. Fixed conventional BIOS profile.
import json
import sys
from defusedxml import ElementTree as ET

if not __debug__:
    raise ValueError("XML validation requires assertions enabled")
with open(sys.argv[1],"rb") as f:
    data=f.read(65537)
assert 0<len(data)<=65536 and b"<!DOCTYPE" not in data.upper() and b"<!ENTITY" not in data.upper()
root=ET.fromstring(data,forbid_dtd=True,forbid_entities=True,forbid_external=True)
assert root.tag=="domain" and root.get("type") in ("qemu","kvm")
os=root.find("os")
assert os is not None and not os.get("firmware") and os.find("loader") is None and os.find("nvram") is None
kind=os.find("type")
assert kind is not None and kind.text=="hvm" and kind.get("arch")=="x86_64"
devices=root.find("devices")
assert devices is not None
# No passthrough, external boot media, NIC or other stateful devices.
assert not any(x.tag in ("hostdev","tpm","filesystem","interface","redirdev","shmem","memory","vsock","smartcard") for x in devices)
disks=devices.findall("disk")
assert len(disks)==1
d=disks[0]
assert d.get("type")=="file" and d.get("device")=="disk"
assert d.find("driver") is not None and d.find("driver").get("type")=="qcow2"
assert d.find("source") is not None and set(d.find("source").attrib)=={"file"}
assert d.find("target") is not None and d.find("target").get("bus")=="virtio"
assert d.find("encryption") is None and d.find("dataStore") is None
back=d.find("backingStore")
assert back is None or (not list(back) and not back.attrib)
mem=root.find("memory")
assert mem is not None and mem.get("unit","KiB")=="KiB"
memory=int(mem.text)
vcpu=int(root.findtext("vcpu"))
assert 131072<=memory<=67108864 and 1<=vcpu<=64
print(json.dumps(dict(uuid=root.findtext("uuid"),name=root.findtext("name"),disk=d.find("source").get("file"),memory_kib=memory,vcpu=vcpu)))
