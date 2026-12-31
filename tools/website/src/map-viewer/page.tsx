// The elements of the map viewer. It is not made of components: main.ts finds these by their names, and changes them by itself.

import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "@fontsource/ibm-plex-sans/latin-ext-400.css";
import "@fontsource/ibm-plex-sans-condensed/latin-400.css";
import "../site/loading.css";
import "./style.css";
import { useEffect } from "react";
import { Sign } from "../site/ui";
import { Loading } from "./loading";

export default function MapViewer() {
  useEffect(() => {
    document.body.dataset.sheet = "none";
    // Until main.ts is there, and draws the same again
    const loading = new Loading(document.getElementById("loading")!);
    loading.begin(null);
    void loading.start("page");
    void import("./main");
  }, []);
  return (
    <>
        <div id="site"></div>
        <header id="top">
          <h1>Map viewer</h1>
          <label className="button"><span>Open another file</span><input className="file" type="file" accept=".db,.sqlite,.sqlite3" multiple /></label>
          <button type="button" id="story-open" className="button" aria-expanded="false" aria-controls="story" hidden>Main quests</button>
        </header>
        <section id="pick" className="pane" aria-label="Map">
          <h2 className="head">Map</h2>
          <div id="search">
            <input id="map" type="text" role="combobox" aria-label="Map" aria-expanded="false" aria-controls="maps" aria-autocomplete="list" autoComplete="off" spellCheck={false} placeholder="Find a map" />
            <ul id="maps" role="listbox" aria-label="Maps" hidden></ul>
          </div>
          <div id="row">
            <div id="continents" role="group" aria-label="Whole continents"></div>
            <label className="button"><span>Open a file</span><input className="file" type="file" accept=".db,.sqlite,.sqlite3" multiple /></label>
          </div>
          <p id="mission" hidden></p>
          <p id="about"></p>
          <div id="elsewhere"></div>
        </section>
        <section id="layers" className="pane sheet" aria-label="What is drawn"></section>
        <main>
          <canvas id="scene" hidden></canvas>
          <div id="land" hidden></div>
          <canvas id="view" tabIndex={0} aria-label="Map. Drag to move, scroll to zoom, arrow keys and plus or minus also work."></canvas>
          <div id="tip" hidden></div>
          <div id="heat"></div>
          <div id="zoom">
            <button type="button" data-zoom="in" aria-label="Zoom in">+</button>
            <button type="button" data-zoom="out" aria-label="Zoom out">−</button>
            <button type="button" data-zoom="all" aria-label="Whole map" title="Whole map"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 6V2h4M10 2h4v4M14 10v4h-4M6 14H2v-4" /></svg></button>
            <button type="button" id="deep" data-zoom="deep">3D</button>
            <button type="button" id="walk" data-zoom="walk" aria-label="Walk there" title="Walk there on foot" hidden><Sign of="walk" size={18} /></button>
          </div>
          <p id="turning" hidden>Drag with the right mouse button or two fingers to turn, or use Q, E, R and F.</p>
          <div id="scale"><span id="cursor"></span><span id="bar"></span></div>
          <p id="unpacking" role="status" hidden></p>
          <div id="loading" className="loading-screen" role="status" aria-live="off"></div>
          <div id="open" hidden>
            <h2>Open a world database</h2>
            <p id="open-why"></p>
            <label className="button main"><span>Choose world.db</span><input className="file" type="file" accept=".db,.sqlite,.sqlite3" multiple /></label>
            <p>You can also drop the file anywhere on this page. It stays on your computer.</p>
          </div>
        </main>
        <div id="right">
          <section id="details" className="pane" aria-live="polite" hidden></section>
          <section id="story" className="pane" aria-label="Main quests" hidden></section>
          <section id="more" className="pane" aria-label="More about this map" hidden></section>
          <section id="places" className="pane sheet" aria-label="Places"></section>
        </div>
        <footer id="keys">
          <span><kbd>+</kbd><kbd>−</kbd>Zoom</span>
          <span><kbd>0</kbd>Whole map</span>
          <span><kbd>3</kbd>3D</span>
          <span><kbd>Esc</kbd>Close</span>
          <span><kbd>Ctrl F</kbd>Find a map</span>
        </footer>
        <nav id="tabs" aria-label="Parts of the page">
          <button type="button" data-sheet="none">Map</button>
          <button type="button" data-sheet="layers">Layers</button>
          <button type="button" data-sheet="places">On this map</button>
          <button type="button" data-sheet="story" id="story-tab" hidden>Quests</button>
        </nav>
    </>
  );
}
