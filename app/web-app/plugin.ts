// What makes the web app open without a network: a service worker that keeps
// the files of the build, and the manifest a browser installs it from.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

const icons = [256, 512].map((size) => ({ src: `icon-${size}.png`, sizes: `${size}x${size}`, type: 'image/png' }));
const manifest = { name: 'Ason Chess Manager', short_name: 'Ason Chess', start_url: './', display: 'standalone', icons };

export function installable(): Plugin {
  return {
    name: 'installable',
    transformIndexHtml: () => [{ tag: 'link', attrs: { rel: 'manifest', href: './manifest.webmanifest' }, injectTo: 'head' }],
    generateBundle(_, bundle) {
      for (const { src } of icons) {
        this.emitFile({ type: 'asset', fileName: src, source: readFileSync(fileURLToPath(new URL(src, import.meta.url))) });
      }
      this.emitFile({ type: 'asset', fileName: 'manifest.webmanifest', source: JSON.stringify(manifest) });
      const files = ['./', 'index.html', 'register.html', 'manifest.webmanifest', ...icons.map((i) => i.src), ...Object.keys(bundle)];
      // A new build has a new name for its cache; the old one is dropped.
      const hash = createHash('sha256');
      for (const chunk of Object.values(bundle)) hash.update(chunk.type === 'chunk' ? chunk.code : chunk.source);
      const template = readFileSync(fileURLToPath(new URL('./sw.js', import.meta.url)), 'utf8');
      this.emitFile({
        type: 'asset', fileName: 'sw.js',
        source: template.replace('__CACHE__', JSON.stringify(`app-${hash.digest('hex').slice(0, 12)}`)).replace('__FILES__', JSON.stringify([...new Set(files)])),
      });
    },
  };
}
