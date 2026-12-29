declare module '*.css';
declare module '*?url' { const url: string; export default url; }
declare module '*?raw' { const text: string; export default text; }
declare module '*.mp3' { const sound: string; export default sound; }
declare module '*.opus.bin' { const pack: string; export default pack; }
declare module 'a3:media' {
  export const speech: Record<string, string>;
  export const sounds: Record<string, string>;
}
