import { defineConfig, type Plugin } from "vite";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { join, relative } from "node:path";

const version = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")).version;

// After the build, stamp the service worker with the list of files to keep offline and a build
// ID, so a new release is detected and offered as "Update ready".
function serviceWorkerManifest(): Plugin {
  return {
    name: "fq-service-worker-manifest",
    apply: "build",
    closeBundle() {
      const dist = new URL("./dist", import.meta.url).pathname;
      const files: string[] = [];
      const walk = (dir: string) => {
        for (const name of readdirSync(dir)) {
          const path = join(dir, name);
          if (statSync(path).isDirectory()) walk(path);
          else files.push("/" + relative(dist, path).replaceAll("\\", "/"));
        }
      };
      walk(dist);
      // Large optional assets are cached on first use instead of at install.
      const precache = files.filter((f) => f !== "/sw.js" && !f.endsWith(".map") && !f.startsWith("/models/") && !/^\/assets\/ort[.-]/.test(f));
      const hash = createHash("sha256");
      for (const f of precache.sort()) hash.update(f).update(readFileSync(join(dist, f)));
      const build = hash.digest("hex").slice(0, 16);
      const sw = join(dist, "sw.js");
      if (existsSync(sw)) {
        writeFileSync(
          sw,
          readFileSync(sw, "utf8")
            .replace('"__PRECACHE__"', JSON.stringify(["/", ...precache.filter((f) => f !== "/index.html")]))
            .replace("__BUILD__", build),
        );
      }
      writeFileSync(join(dist, "version.json"), JSON.stringify({ version, build }) + "\n");
    },
  };
}

export default defineConfig({
  define: { __APP_VERSION__: JSON.stringify(version) },
  worker: { format: "es" },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true, sourcemap: false },
  optimizeDeps: { exclude: ["onnxruntime-web"] },
  server: {
    headers: { "Cross-Origin-Opener-Policy": "same-origin" },
    proxy: { "/v1": "http://127.0.0.1:3000", "/migrate": "http://127.0.0.1:3000" },
  },
  plugins: [serviceWorkerManifest()],
});
