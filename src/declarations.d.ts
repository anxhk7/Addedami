/// <reference types="@electron-forge/plugin-vite/forge-vite-env" />
/// <reference types="vite/types/importMeta.d.ts" />
declare module '*.css';
declare module '*.png' {
  const url: string;
  export default url;
}
declare module '*.svg' {
  const url: string;
  export default url;
}

interface Window {
  addedami: import('./preload.ts').Api;
}
