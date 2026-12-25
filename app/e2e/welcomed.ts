/** Every test but S32's own starts as someone who has seen the welcome. */
export const welcomed = (port: number) => ({ cookies: [], origins: [{ origin: `http://localhost:${port}`, localStorage: [{ name: 'welcomed', value: '1' }] }] });
