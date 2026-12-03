# U²-Net (u2netp model)

The web app and Docker image include the u2netp background-removal model, run on the device with
onnxruntime-web. It is downloaded at build time from rembg's published artifact and checked
against a pinned SHA-256 (`309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8`,
see `web/scripts/prepare-assets.mjs`); it is not stored in this repository.

U²-Net: Xuebin Qin, Zichen Zhang, Chenyang Huang, Masood Dehghan, Osmar Zaiane and Martin
Jagersand, "U²-Net: Going Deeper with Nested U-Structure for Salient Object Detection" (2020).
Upstream: https://github.com/xuebinqin/U-2-Net (Apache-2.0; see LICENSE.txt in this folder).

Model source: https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx. The
preprocessing (320×320 input, scaling, ImageNet mean and standard deviation, min-max mask) follows
rembg's U2NETP session. `web/src/processing.ts` is FashionablyQuick's own implementation; it does
not include rembg code.
