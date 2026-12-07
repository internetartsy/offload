// Lets the type check accept Vite's CSS side-effect imports (main.js).
declare module "*.css";
// …and the bundled hero stills, which Vite turns into a URL string.
declare module "*.jpg" {
  const src: string;
  export default src;
}
