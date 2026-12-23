#!/usr/bin/env python3
"""Independent official Azure SDK against genuine Azurite HTTPS."""
import os
import sys
import json
import datetime
from pathlib import Path
from azure.storage.blob import BlobServiceClient,generate_container_sas,ContainerSasPermissions
root=Path(sys.argv[1]);origin=sys.argv[2];account="mbtestaccount"
svc=BlobServiceClient(account_url=f"{origin}/{account}",credential=(root/"account-key").read_text().strip(),
    api_version="2021-12-02",connection_verify=str(root/"ca.pem"))
for container in ("source","archive","recovery"):
    svc.create_container(container)
    sas=generate_container_sas(account,container,account_key=(root/"account-key").read_text().strip(),
        permission=ContainerSasPermissions(read=True,create=container!="source",write=container!="source"),
        expiry=datetime.datetime.now(datetime.timezone.utc)+datetime.timedelta(minutes=30),protocol="https")
    (root/(container+".sas")).write_text(sas)
    (root/(container+".json")).write_text(json.dumps({"provider":"azure-blob","account":account,"bucket":container,
        "credential_file":str(root/(container+".sas")),"azure_emulator_origin":origin}))
obj=svc.get_blob_client("source","data.bin")
obj.upload_blob((root/"source.bin").read_bytes(),overwrite=False)
(root/"source-etag").write_text(obj.get_blob_properties().etag)
