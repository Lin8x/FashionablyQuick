FROM rclone/rclone:1.76.0 AS cloud-tools

FROM node:24-bookworm-slim AS build
WORKDIR /app
COPY package*.json ./
RUN npm ci
COPY . .
RUN npm run build && npm prune --omit=dev

FROM node:24-bookworm-slim
ENV NODE_ENV=production HOST=0.0.0.0 PORT=3000 DATA_DIR=/data IMAGE_PYTHON=/opt/images/bin/python OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
RUN apt-get update && apt-get install -y --no-install-recommends python3 python3-venv ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=cloud-tools /usr/local/bin/rclone /usr/local/bin/rclone
WORKDIR /app
COPY workers/images/requirements.txt /tmp/image-requirements.txt
RUN python3 -m venv /opt/images && /opt/images/bin/pip install --no-cache-dir -r /tmp/image-requirements.txt
COPY --from=build /app/node_modules ./node_modules
COPY --from=build /app/dist ./dist
COPY apps/api ./apps/api
COPY packages ./packages
COPY workers ./workers
COPY scripts ./scripts
COPY package.json ./
RUN DATA_DIR=/opt/image-assets python3 scripts/download-model.py
ENV IMAGE_MODEL=/opt/image-assets/models/u2netp.onnx
RUN mkdir /data && chown node:node /data
USER node
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s CMD node -e "fetch('http://127.0.0.1:3000/health/ready').then(r=>process.exit(r.ok?0:1)).catch(()=>process.exit(1))"
CMD ["node","--max-old-space-size=160","apps/api/server.js"]
