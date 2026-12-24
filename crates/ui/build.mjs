import { build } from "esbuild";
import { copyFile } from "node:fs/promises";

await build({
  entryPoints: ["web/main.jsx"],
  bundle: true,
  minify: true,
  jsx: "automatic",
  outfile: "dist/app.js",
  target: ["chrome105", "safari16"],
});
await copyFile("web/index.html", "dist/index.html");
