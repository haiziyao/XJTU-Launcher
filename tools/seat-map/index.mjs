// Build the optional viewer from the same staged, licensed plugin as mobile.
// Never check in the floor plans, models, renderer, or generated bundle.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const parts = [
  'data/floors',
  'data/drawings',
  'data/rooms',
  'vendor/lucide/icons',
  'src/catalog',
  'src/navigation',
  'src/plan',
  'src/stage',
  'src/markers',
  'vendor/three/three.min',
  'src/primitives',
  'src/floors',
  'src/rooms',
  'src/overlays',
];
const digest = '7732732708773c251a7763fdf32298f0a283d7472be45ce51fad64a3c56ea54a';
export function seatAssets(root) {
  if (!root) return new Map();
  const read = (file) => {
    const content = readFileSync(resolve(root, file), 'utf8').replace(/\r\n?/g, '\n');
    if (content.length > 1024 * 1024) throw new Error('选座资源超限');
    return content;
  };
  const scripts = parts.map((file) => read(file + '.js'));
  const mobile = read('app24.js');
  const rank = mobile.slice(
    mobile.indexOf('function rank24('),
    mobile.indexOf('function seatActions('),
  );
  const style = read('src/style.css');
  const license = ['three', 'lucide'].map((name) => read('vendor/' + name + '/LICENSE')).join('\n');
  const hash = createHash('sha256')
    .update(JSON.stringify([...scripts, rank, style, license]))
    .digest('hex');
  if (hash !== digest) throw new Error('选座资源校验失败，请检查本地地图版本');
  const local = (name) => readFileSync(new URL(name, import.meta.url), 'utf8');
  const adapter = local('viewer.js').replace('/* mobile-ranking */', () => rank);
  // WebKit treats the sandbox as an opaque origin, including for 'self'.
  // Use one document with a hash-authorized script. No extra origin, network
  // permission or allow-same-origin is needed in the child.
  const script = scripts.concat(adapter).join('\n;\n').replace(/\r\n?/g, '\n');
  const css = style + '\n' + local('viewer.css');
  if (/<\/script/i.test(script) || /<\/style/i.test(css))
    throw new Error('选座资源包含无效的文档标记');
  const html = local('viewer.html')
    .replace('__VIEWER_DIGEST__', createHash('sha256').update(script).digest('base64'))
    .replace('/* viewer-style */', () => css)
    .replace('/* viewer-source */', () => script);
  return new Map([
    ['viewer.html', html],
    ['LICENSE.txt', license],
  ]);
}

export function seatMap() {
  const mobile = '../XJTU-Launcher-Mobile/';
  const source =
    process.env.LAUNCHER_SEAT_PLUGIN ??
    [
      mobile + 'android/app/build/generated/seatAssets/seat-plugin',
      mobile + 'ios/build/seat-plugin',
      '../XJTU-Launcher-Private/target/launcher-assets/seat-plugin',
    ].find((root) => existsSync(resolve(root, 'app24.js')));
  const assets = seatAssets(source);
  const folder = 'seat-map/';
  return {
    name: 'library-seat-map',
    config: () => ({ define: { __SEAT_MAP__: JSON.stringify(assets.size > 0) } }),
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const path = req.url?.split('?')[0];
        if (!path?.startsWith('/' + folder)) return next();
        const name = path.slice(folder.length + 1);
        if (!assets.has(name)) {
          res.statusCode = 404;
          res.end();
          return;
        }
        const mime = { html: 'text/html', txt: 'text/plain' };
        res.setHeader('Content-Type', mime[name.split('.').pop()] + '; charset=utf-8');
        res.setHeader('Cache-Control', 'no-store');
        res.end(assets.get(name));
      });
    },
    generateBundle() {
      for (const [name, source] of assets)
        this.emitFile({ type: 'asset', fileName: folder + name, source });
    },
  };
}
