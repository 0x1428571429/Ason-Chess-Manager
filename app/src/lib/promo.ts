/** The QR code under the big screen: the organizer's to change or switch off. */
export interface Promo { show: boolean; link: string; caption: string }

const APP_STORE = 'https://apps.apple.com/app/id6850261514';

export function loadPromo(caption: string): Promo {
  const fallback = { show: true, link: APP_STORE, caption };
  try {
    return { ...fallback, ...JSON.parse(localStorage.getItem('promo') ?? '{}') };
  } catch {
    return fallback;
  }
}

/** Only what the organizer changed is kept, so that the usual caption follows the language. */
export function savePromo(promo: Promo, usualCaption: string) {
  const { caption, ...rest } = promo;
  localStorage.setItem('promo', JSON.stringify(caption === usualCaption ? rest : promo));
}
