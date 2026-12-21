"""Upload a versioned APK using the ECS role, with no stored upload credentials."""
import base64
import email.utils
import hashlib
import hmac
import json
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET


def credentials():
    metadata = "http://100.100.100.200/latest/"
    req = urllib.request.Request(
        metadata + "api/token", method="PUT",
        headers={"X-aliyun-ecs-metadata-token-ttl-seconds": "60"})
    with urllib.request.urlopen(req, timeout=5) as response:
        token = response.read().decode()
    req = urllib.request.Request(
        metadata + "meta-data/ram/security-credentials/XjtuLauncherDownloadCert",
        headers={"X-aliyun-ecs-metadata-token": token})
    with urllib.request.urlopen(req, timeout=5) as response:
        return json.load(response)


def upload(name, content):
    role = credentials()
    path = "/android-preview/" + name
    mime = "application/vnd.android.package-archive"
    date = email.utils.formatdate(usegmt=True)
    checksum = base64.b64encode(hashlib.md5(content).digest()).decode()
    headers = {"x-oss-forbid-overwrite": "true", "x-oss-security-token": role["SecurityToken"]}
    canonical = "PUT\n{}\n{}\n{}\n".format(checksum, mime, date)
    canonical += "".join(k + ":" + headers[k] + "\n" for k in sorted(headers))
    canonical += "/xjtu-launcher" + path
    digest = hmac.new(role["AccessKeySecret"].encode(), canonical.encode(), hashlib.sha1)
    signature = base64.b64encode(digest.digest()).decode()
    headers.update({"Date": date, "Content-Type": mime, "Content-MD5": checksum,
                    "Content-Disposition": "attachment; filename=" + name,
                    "Authorization": "OSS " + role["AccessKeyId"] + ":" + signature})
    request = urllib.request.Request(
        "https://xjtu-launcher.oss-cn-beijing-internal.aliyuncs.com" + path,
        method="PUT", data=content, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            print("OSS upload", response.status, name)
    except urllib.error.HTTPError as error:
        code = ET.fromstring(error.read()).findtext("Code")
        if error.code == 409 and code == "FileAlreadyExists":
            # Retry after an interrupted sync. The caller checks the actual bytes.
            print("Verifying existing object", name)
            return
        raise RuntimeError("OSS upload failed: {} {}".format(error.code, code)) from None
