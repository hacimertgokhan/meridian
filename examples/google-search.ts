/**
 * Adım adım akış örneği: seçilen tarayıcıda Google araması.
 *   npm run example:google              # normal
 *   npm run example:google -- --step    # her adımda Enter bekler
 */
import { Meridian, flow, step } from 'meridian';

await using meridian = await Meridian.launch();

// Hangi pencerede çalışılacağını kullanıcı seçer.
// Sabit bir pencere için: await meridian.window({ process: 'chrome', title: /Google/ })
console.log('Çalışılacak tarayıcı penceresine tıklayın…');
const win = await meridian.pickWindow();

await flow(
  win,
  'Google araması',
  [
    step('Google’ı aç', async (w) => {
      await w.goto('https://www.google.com');
      await w.waitForIdle();
    }),
    step('Arama kutusuna yaz', async (w) => {
      await w.type('meridian otomasyon');
      await w.press('Enter');
    }),
    step('Sonuçları bekle', (w) => w.waitForText('Tümü', { timeout: 10_000 })),
    step('Ekran görüntüsü al', (w) => w.screenshot({ path: 'sonuc.png' })),
  ],
  { interactive: process.argv.includes('--step') },
);
