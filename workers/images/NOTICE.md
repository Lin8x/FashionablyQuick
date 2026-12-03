# Local inference attribution

U²-Net: Xuebin Qin, Zichen Zhang, Chenyang Huang, Masood Dehghan, Osmar Zaiane and Martin Jagersand, “U²-Net: Going Deeper with Nested U-Structure for Salient Object Detection” (2020). Upstream code: https://github.com/xuebinqin/U-2-Net (Apache-2.0; see U2NET-LICENSE.txt).

Model source: https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx . Model choice, published checksum and preprocessing conventions were checked against the upstream rembg U2NETP session and base session documentation/source:
- https://github.com/danielgatis/rembg/blob/main/rembg/sessions/u2netp.py
- https://github.com/danielgatis/rembg/blob/main/rembg/sessions/base.py

`process.py` is a separate minimal implementation of local inference with RGBA preservation, constant-mask guard and palette suggestions. It does not redistribute rembg package code or load a remote service. Weights are installed explicitly, not committed to this repository. Installer verifies SHA-256 `309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8`.

NumPy, ONNX Runtime and Pillow retain their own package licenses in their distributions. A full image/dependency license inventory and representative garment/cosmetic model quality review remain release checks.
