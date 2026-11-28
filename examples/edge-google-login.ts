/**
 * ZATEN AÇIK bir Edge penceresinde Google'a giriş yapar (oturumu taşımaz).
 * Oturumu başka tarayıcıya taşımak için: examples/google-session-transfer.ts
 *
 *   npm run example:edge-login -- --email kullanici@gmail.com --password şifre
 *   npm run example:edge-login -- -e ... -p ... --pick
 */
import { Seyir } from 'seyir';

import { credentials, parseCli } from './lib/args.js';
import { loginGoogle } from './lib/google-login.js';

const cli = parseCli();
const creds = await credentials(cli);

await using seyir = await Seyir.launch();

// --pick ile fareyle seç; yoksa en öndeki Edge.
const win = cli.pick ? await seyir.pickWindow() : await seyir.window({ process: 'msedge' });
await win.highlight('active');

await loginGoogle(win, creds);
console.log(`\n✓ ${creds.email} ile giriş yapıldı.`);
