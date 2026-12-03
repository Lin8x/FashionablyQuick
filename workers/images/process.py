"""Local CPU foreground mask. No network access or automatic model downloads."""
import json
import sys
from pathlib import Path
import numpy as np
import onnxruntime as ort
from PIL import Image, ImageChops

source, target, model = map(Path, sys.argv[1:4])
Image.MAX_IMAGE_PIXELS = 16_000_000
options = ort.SessionOptions()
options.intra_op_num_threads = 1
options.inter_op_num_threads = 1
options.enable_cpu_mem_arena = False
session = ort.InferenceSession(str(model), sess_options=options, providers=['CPUExecutionProvider'])
image = Image.open(source).convert('RGBA')
image.thumbnail((1600, 1600), Image.Resampling.LANCZOS)
rgb = np.asarray(image.convert('RGB').resize((320, 320), Image.Resampling.LANCZOS), dtype=np.float32)
rgb /= max(float(rgb.max()), 1e-6)
rgb = (rgb - np.array([.485, .456, .406], dtype=np.float32)) / np.array([.229, .224, .225], dtype=np.float32)
prediction = session.run(None, {session.get_inputs()[0].name: rgb.transpose(2, 0, 1)[None].astype(np.float32)})[0][0, 0]
span = float(prediction.max() - prediction.min())
if span < 1e-6:
    raise ValueError('No usable foreground mask detected')
mask = Image.fromarray(np.uint8(np.clip((prediction - prediction.min()) / span, 0, 1) * 255)).resize(image.size, Image.Resampling.LANCZOS)
mask = ImageChops.multiply(mask, image.getchannel('A'))
image.putalpha(mask)
bbox = mask.getbbox()
if not bbox:
    raise ValueError('No foreground detected')
image = image.crop(bbox)
image.save(target, 'PNG')
# Palette clustering runs in the API against this RGBA foreground, never the canvas.
print(json.dumps({'model': 'u2netp', 'confidence': None}))
