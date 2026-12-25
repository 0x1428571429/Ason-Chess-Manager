// FX-16: two invented names in each of 35 languages, one of 60 characters and a
// club of 40, on top of FX-02@R5.
import type { Tournament } from '../src/lib/api';

export const NAMES: Record<string, [string, string]> = {
  en: ['Ashgrove, Tobin', 'Quillfeather, Wren'], de: ['Grünwaldner, Jörg', 'Weißenfuß, Käthe'], fr: ['Lefèvrier, Éloïse', 'Brûlefer, Gaëtan'],
  es: ['Peñalmonte, Iñaki', 'Cordobín, Úrsula'], pt: ['Sertãozinho, João', 'Conceiçal, Márcia'], it: ['Valdombroso, Nicolò', 'Ferrandelli, Chiara'],
  nl: ['van der Zandpoel, IJsbrand', 'Kuipersteeg, Fenna'], pl: ['Źródłowski, Łukasz', 'Gęsiorek, Świętosława'], cs: ['Hřebíček, Vojtěch', 'Šťovíčková, Růžena'],
  hu: ['Kőszegfalvi, Ödön', 'Fűrészné, Űrsula'], ro: ['Țurcăneanu, Ștefăniță', 'Bălțăteanu, Ioana'], hr: ['Đurđevačić, Željko', 'Čulić, Ljiljana'],
  sr: ['Ђурђевачки, Љубиша', 'Ћирковачић, Наташа'], bg: ['Щърбанов, Йордан', 'Въжарова, Ралица'], ru: ['Ярославцев, Ёж', 'Щеглонова, Юлия'],
  uk: ['Ґудзенко, Євген', 'Їжакевич, Олеся'], el: ['Παπαδόγιαννης, Ξενοφών', 'Ψαρομήλιγκου, Δέσποινα'], tr: ['Çağlayanoğlu, İlkışık', 'Şentürkmen, Gülşah'],
  vi: ['Nguyễn Thử, Đặng', 'Trần Mẫu, Phượng'], da: ['Østerbølle, Søren', 'Aagård-Kjær, Æbbe'], sv: ['Åkerlöf, Björn', 'Sjöström-Ek, Märta'],
  fi: ['Jääskeläinen-Testi, Yrjö', 'Hämäläistö, Äänis'], ar: ['الزعفراني, تميم', 'القنديلي, رنيم'], fa: ['گلپایگانی‌نمونه, پژمان', 'چمن‌آرا, ژاله'],
  he: ['אלמוגי, נדב', 'שקדיאל, תמר'], hi: ['काल्पनिक, आदित्य', 'उदाहरणी, ज्ञानेश्वरी'], th: ['ตัวอย่างดี, สมชาย', 'สมมุติพร, กัญญา'],
  ka: ['მაგალითაძე, გიორგი', 'ნიმუშიძე, ქეთევან'], hy: ['Օրինակյան, Արամ', 'Նմուշյան, Անահիտ'], bn: ['নমুনা, অরিন্দম', 'কাল্পনিক, মৌসুমী'],
  ta: ['மாதிரி, அருண்', 'கற்பனை, கவிதா'], zh: ['测试员, 晓龙', '样例, 思琪'], 'zh-Hant': ['測試員, 曉龍', '樣例, 書嫻'],
  ja: ['見本田, はるか', 'サンプル, タロウ'], ko: ['견본, 서준', '예시, 하늘'],
};
export const LONG = 'Vandersloot-Bartholomew Featherstonehaugh, Maximiliana Rose';
export const CLUB = 'The Imaginary Lakeside Chess Association';

export function fx16(t: Tournament) {
  const names = [...Object.values(NAMES).flat(), `${LONG}a`];
  t.players = names.map((name, i) => ({ ...t.players[i % t.players.length]!, ...t.players[i], ...(i >= 40 && { enteredAtRound: 5 }), name, fideId: 8600001 + i }));
  t.players[0]!.club = CLUB;
}
