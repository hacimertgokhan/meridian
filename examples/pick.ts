/**
 * Fareyle bir tarayıcı penceresi seçip içindeki yazıları okur.
 * Hiçbir yere tıklamaz ya da yazmaz.
 *   npm run pick
 */
import { Seyir, isSeyirError } from 'seyir';

await using seyir = await Seyir.launch();

console.log('Bir tarayıcı penceresinin üzerine gelin ve tıklayın (Esc = iptal)…');
try {
  const win = await seyir.pickWindow({ timeout: 60_000 });
  await win.highlight('active');
  console.log(`\nSeçildi: ${win.title}  (kimlik ${win.id})\n`);

  const page = await win.read({ lang: 'tr' });
  for (const line of page.lines.slice(0, 20)) console.log(`  ${line.text}`);
  console.log(`\n${page.lines.length} satır okundu. Bu pencereye kodda şöyle bağlanabilirsiniz:`);
  console.log(`  await seyir.window(${win.id})`);

  await new Promise((r) => setTimeout(r, 1500)); // işaret biraz görünsün
} catch (e) {
  if (isSeyirError(e, 'CANCELLED')) console.log('İptal edildi.');
  else throw e;
}
