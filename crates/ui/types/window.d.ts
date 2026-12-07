/*
  What the instrument's web view adds to the window: the part of Tauri's global API the page uses,
  which `withGlobalTauri` in `tauri.conf.json` puts there. Declared here, rather than cast where it
  is read, so that the checker holds every use of it to these types.
*/

/** The window the page runs in, as Tauri hands it over. */
interface TauriWindow {
  minimize(): Promise<void>;
  close(): Promise<void>;
  isResizable(): Promise<boolean>;
}

/** The part of Tauri's global API the page uses. */
interface Tauri {
  core: { invoke(command: string, argument?: object): Promise<unknown> };
  event: {
    listen(event: string, heard: (event: { payload: unknown }) => void): Promise<() => void>;
  };
  window: { getCurrentWindow(): TauriWindow };
}

interface Window {
  readonly __TAURI__: Tauri;
}
