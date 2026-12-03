"""Explicit model installation. Source: rembg's published U2NETP artifact."""
import hashlib
import os
from pathlib import Path
import urllib.request
root = Path(os.environ.get('DATA_DIR', 'data')) / 'models'
root.mkdir(parents=True, exist_ok=True)
target = root / 'u2netp.onnx'
staging = root / 'u2netp.download'
url = 'https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx'
try:
    with urllib.request.urlopen(url, timeout=60) as response, staging.open('wb') as output:
        total = 0
        while chunk := response.read(65536):
            total += len(chunk)
            if total > 10_000_000:
                raise ValueError('Unexpected model size')
            output.write(chunk)
    # Pinned SHA-256 of the upstream artifact, checked alongside upstream MD5 on initial validation.
    if hashlib.sha256(staging.read_bytes()).hexdigest() != '309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8':
        raise ValueError('Upstream model checksum mismatch')
    staging.replace(target)
    print('Installed U2NETP. SHA-256:', hashlib.sha256(target.read_bytes()).hexdigest())
finally:
    staging.unlink(missing_ok=True)
