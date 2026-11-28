/**
 * Ekran tabanlı (OCR) Google giriş akışı. Hem mevcut hem kontrollü tarayıcıda çalışır.
 * Google ek doğrulama isterse (2FA, CAPTCHA, "Bu siz misiniz?") durur ve elle
 * tamamlanmasını ister; bu kontrolleri aşmaya çalışmaz.
 */
import { flow, step, type Window } from 'meridian';

export type State = 'challenge' | 'error' | 'password' | 'email' | 'chooser' | 'signedIn';

const MARKERS: [State, string[]][] = [
  ['challenge', ["Verify it's you", 'Bu siz misiniz', '2-Step Verification', '2 Adımlı Doğrulama',
    'may not be secure', 'güvenli olmayabilir', 'Type the text you hear or see', "I'm not a robot", 'Ben robot değilim']],
  ['error', ['Wrong password', 'Yanlış şifre', "Couldn't find your Google Account", 'Google Hesabınız bulunamadı',
    "Couldn't sign you in", 'Oturum açılamadı']],
  ['password', ['Enter your password', 'Şifrenizi girin', 'Show password', 'Şifreyi göster']],
  ['email', ['Email or phone', 'E-posta adresi veya telefon', 'E-posta veya telefon',
    'Use your Google Account', 'Google Hesabınızı kullanın']],
  ['chooser', ['Choose an account', 'Hesap seçin', 'Use another account', 'Başka bir hesap kullan']],
  ['signedIn', ['Personal info', 'Kişisel bilgiler', 'Data & privacy', 'Veri ve gizlilik',
    'People & sharing', 'Kişiler ve paylaşım', 'Manage your Google Account', 'Google Hesabınızı yönetin']],
];

const LABEL: Record<State, string> = {
  challenge: 'ek doğrulama ekranı',
  error: 'hata ekranı',
  password: 'şifre sayfası',
  email: 'e-posta sayfası',
  chooser: 'hesap seçme sayfası',
  signedIn: 'hesap sayfası (oturum açık)',
};

export interface Credentials {
  email: string;
  password: string;
}

/** Verilen pencerede Google'a giriş yapar. Başarısızsa anlamlı bir hata fırlatır. */
export async function loginGoogle(win: Window, { email, password }: Credentials): Promise<void> {
  let state: State;
  await flow(win, 'Google girişi', [
    step('Giriş sayfasını aç', async (w) => {
      await w.goto('https://accounts.google.com/');
      await w.waitForIdle();
      state = (await waitForState(w, ['email', 'chooser', 'password', 'signedIn'], 20_000)).state;
      note(`ekran: ${LABEL[state]}`);
    }),

    step('E-postayı gir', async (w) => {
      if (state === 'signedIn' || state === 'password') return note('e-posta adımı gerekmiyor');
      if (state === 'chooser') {
        await w.click(await textOf(w, ['Use another account', 'Başka bir hesap kullan']));
        await waitForState(w, ['email'], 10_000);
      }
      await w.click(await textOf(w, ['Email or phone', 'E-posta adresi veya telefon', 'E-posta veya telefon']));
      await w.press('Control+A');
      await w.type(email, { delay: 15 });
      await w.press('Enter');
      state = (await waitForState(w, ['password'], 15_000)).state;
      note(`ekran: ${LABEL[state]}`);
    }),

    step('Şifreyi gir', async (w) => {
      if (state === 'signedIn') return note('zaten oturum açık');
      await w.waitForIdle({ stable: 400 });
      // Tıklama yok: Google şifre alanını kendisi odaklar.
      await w.type(password, { delay: 15 });
      await w.press('Enter');
    }),

    step('Girişi doğrula', async (w) => {
      state = (await waitForState(w, ['signedIn'], 25_000)).state;
      note(`ekran: ${LABEL[state]}`);
    }),
  ]);
}

async function detect(w: Window): Promise<{ state: State; text: string } | undefined> {
  const screen = fold(await w.text());
  for (const [s, texts] of MARKERS) {
    const text = texts.find((t) => screen.includes(fold(t)));
    if (text) return { state: s, text };
  }
}

async function waitForState(w: Window, wanted: State[], timeout: number) {
  const until = Date.now() + timeout;
  let last = 'tanınmayan sayfa';
  for (;;) {
    const d = await detect(w);
    if (d?.state === 'challenge') throw new Error(`Google ek doğrulama istiyor ("${d.text}"); lütfen elle tamamlayın.`);
    if (d?.state === 'error') throw new Error(`Google hata verdi: "${d.text}"`);
    if (d && wanted.includes(d.state)) return d;
    if (d) last = LABEL[d.state];
    if (Date.now() > until) throw new Error(`${wanted.map((s) => LABEL[s]).join(' / ')} gelmedi (son görülen: ${last})`);
    await new Promise((r) => setTimeout(r, 300));
  }
}

async function textOf(w: Window, texts: string[]): Promise<string> {
  const screen = fold(await w.text());
  const t = texts.find((x) => screen.includes(fold(x)));
  if (!t) throw new Error(`ekranda yok: ${texts.join(' | ')}`);
  return t;
}

function fold(s: string): string {
  return s
    .toLocaleLowerCase('tr')
    .replace(/[ıi̇]/g, 'i')
    .replace(/[’‘`]/g, "'")
    .replace(/\s+/g, ' ');
}

function note(msg: string): void {
  console.log(`        \x1b[90m${msg}\x1b[0m`);
}
