import { defineConfig } from 'vite';

// Folds script, styles and the WebAssembly module into one HTML file that
// opens straight from disk, with no server.
const single = {
  name: 'single-file',
  enforce: 'post',
  generateBundle(_, bundle) {
    const html = bundle['index.html'];
    for (const [name, file] of Object.entries(bundle)) {
      if (name.endsWith('.js')) {
        html.source = html.source.replace(/<script type="module"[^>]*><\/script>/, '');
        const code = file.code.replaceAll('</script', '<\\/script');
        html.source = html.source.replace('</body>', () => `<script type="module">${code}</script>\n</body>`);
      } else if (name.endsWith('.css')) {
        html.source = html.source.replace(/<link rel="stylesheet"[^>]*assets\/[^>]*>/, () => `<style>${file.source}</style>`);
      } else continue;
      delete bundle[name];
    }
  },
};

export default defineConfig({ base: './', build: { assetsInlineLimit: 1e8, target: 'es2022', chunkSizeWarningLimit: 4000, modulePreload: false }, plugins: [single] });
