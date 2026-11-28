import { parseArgs, type ParseArgsConfig } from 'node:util';

import type { Credentials } from './google-login.js';

type Options = NonNullable<ParseArgsConfig['options']>;

/** Ortak CLI çözümleyici: --email/-e, --password/-p, --pick + ekstra seçenekler. */
export function parseCli<T extends Options>(extra?: T) {
  const { values } = parseArgs({
    options: {
      email: { type: 'string', short: 'e' },
      password: { type: 'string', short: 'p' },
      pick: { type: 'boolean', default: false },
      ...(extra ?? {}),
    },
  });
  return values as { email?: string; password?: string; pick?: boolean } & Record<string, unknown>;
}

/** E-posta ve şifreyi döndürür; şifre yoksa terminalde gizli sorar. */
export async function credentials(cli: { email?: string; password?: string }): Promise<Credentials> {
  if (!cli.email) {
    console.error('E-posta gerekli: --email kullanici@gmail.com');
    process.exit(1);
  }
  const password = cli.password ?? (await askHidden(`${cli.email} için şifre: `));
  return { email: cli.email, password };
}

/** Terminalde yazılanı göstermeden okur. */
export function askHidden(question: string): Promise<string> {
  const { stdin, stdout } = process;
  stdout.write(question);
  stdin.setRawMode?.(true);
  stdin.resume();
  stdin.setEncoding('utf8');
  let buf = '';
  return new Promise((resolve) => {
    const onData = (chunk: string) => {
      for (const c of chunk) {
        if (c === '\r' || c === '\n') {
          stdin.setRawMode?.(false);
          stdin.pause();
          stdin.off('data', onData);
          stdout.write('\n');
          return resolve(buf);
        }
        if (c === '\u0003') process.exit(130);
        buf = c === '\u007f' || c === '\b' ? buf.slice(0, -1) : buf + c;
      }
    };
    stdin.on('data', onData);
  });
}
