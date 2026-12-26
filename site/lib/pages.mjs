import { html, raw } from "./html.mjs";
import { REPOSITORY } from "./source.mjs";

const DESCRIPTION = "A tracker for making PICO-8 music with the keyboard. It exports to PICO-8, Picotron, the C64, .ogg files and Nekomata.";

export const LANDSCAPE = { width: 640, height: 360 };

const NAVIGATION = [
  ["manual.html", "Manual"],
  ["changelog.html", "Changelog"],
  [REPOSITORY, "GitHub"],
];

const unbroken = (body) => raw(String(body).replace(/(?<=>[^<]*)PICO-8/g, '<span class="unbroken">PICO-8</span>'));

function page({ file, title, version, body, script }) {
  const links = NAVIGATION.map(([href, text]) => html`<a href="${href}"${href === file && raw(' aria-current="page"')}>${text}</a>`);
  return html`<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<meta name="description" content="${DESCRIPTION}">
<meta property="og:title" content="${title}">
<meta property="og:description" content="${DESCRIPTION}">
<meta property="og:image" content="https://adamico.github.io/pikutracker/images/song-chain-phrase.png">
<meta name="color-scheme" content="dark">
<link rel="icon" href="icon.svg" type="image/svg+xml">
<link rel="preload" href="fonts/pikutracker.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="site.css">
${script && html`<script type="module" src="${script}"></script>`}
</head>
<body>
<a class="skip" href="#main">Skip to the content</a>
<header><a class="logo" href="index.html">pikutracker</a><nav aria-label="Site">${links}</nav></header>
<main id="main">
${unbroken(body)}
</main>
<footer>
<p>${version ? `pikutracker ${version}` : "pikutracker (preview of the next release)"} is open source, under <a href="${REPOSITORY}/blob/main/LICENSE-MIT">MIT</a> or <a href="${REPOSITORY}/blob/main/LICENSE-APACHE">Apache-2.0</a>. <a href="${REPOSITORY}/issues">Report a bug</a></p>
<p>It's not affiliated with Lexaloffle or Dirtywave, and it doesn't include any PICO-8 code.</p>
</footer>
</body>
</html>
`;
}

const ARCHIVES = [
  ["Linux", "x86_64-linux.tar.gz"],
  ["Windows", "x86_64-windows.zip"],
  ["macOS", "macos.tar.gz"],
];

const archive = (version, suffix) =>
  version ? `${REPOSITORY}/releases/download/v${version}/pikutracker-${version}-${suffix}` : `${REPOSITORY}/releases/latest`;

function hero({ version, screenshot }) {
  return html`<section class="hero">
<div>
<h1>Make music for PICO-8</h1>
<p class="lead">pikutracker is a desktop tracker you use with the keyboard. It gives you more room than a cart, and you can export the music to PICO-8 when it's ready.</p>
<p class="actions"><span>Download for</span> ${ARCHIVES.map(([system, suffix]) => html`<a class="button" href="${archive(version, suffix)}">${system}</a> `)}</p>
<p class="actions"><a class="button quiet" href="manual.html">Read the manual</a></p>
<p class="note">${version && `Version ${version}. `}The Windows and macOS builds aren't signed, so <a href="manual.html#install">read how to open them</a>.</p>
</div>
<img class="screen" src="images/song-chain-phrase.png" width="1280" height="720" alt="${screenshot}">
</section>`;
}

const clock = (seconds) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

function tune({ name, title, author, description, seconds, loop }) {
  const audio = `tunes/${name}.ogg`;
  return html`<article class="tune">
<img class="screen" src="tunes/${name}.png" width="${LANDSCAPE.width}" height="${LANDSCAPE.height}" loading="lazy" alt="${title} playing in pikutracker, with the phrase, chain and song on the left and the multitrack on the right">
<div>
<h3>${title}</h3>
<p>By ${author}. ${description}</p>
<div class="player" hidden data-audio="${audio}"${loop && html` data-loop-start="${loop.start}" data-loop-end="${loop.end}"`}>
<button class="button" type="button">Play</button>
<progress max="1" value="0" aria-label="Position in ${title}"></progress>
<span>${clock(seconds)}</span>
<p class="problem" role="status"></p>
</div>
<noscript><audio controls preload="none" src="${audio}"></audio></noscript>
<p><a href="tunes/${name}.ptrk" download>Download the project (.ptrk)</a> and open it with Ctrl+O to see how it's made. You can reuse it under MIT or Apache-2.0.</p>
</div>
</article>`;
}

function tunes(list) {
  return html`<section id="tunes">
<h2>Listen</h2>
<p class="lead">I made the .ogg file with pikutracker's audio export. The built-in synth is tested against recordings of the real PICO-8.</p>
${list.map(tune)}
</section>`;
}

const SONG_PANE = [
  ["", "T1", "T2", "T3", "T4"],
  ["00", "*00", "02", "--", "--"],
  ["01", "01", "03", "--", "--"],
  ["02", "--", "--", "--", "--"],
  ["03", "--", "--", "--", "--"],
];
const CHAIN_PANE = [
  ["", "PHRASE", "TRANSP"],
  ["00", "00", "+00"],
  ["01", "00", "+00"],
  ["02", "*01", "+00"],
  ["03", "--", "---"],
];
const PHRASE_PANE = [
  ["", "NOTE", "INST", "VOL", "FX"],
  ["00", "A-2", "3", "5", "0"],
  ["01", "G-2", "3", "5", "0"],
  ["02", "F-2", "3", "5", "0"],
  ["03", "E-2", "3", "5", "0"],
];

function pane(title, [columns, ...rows], text) {
  const cell = (value) => (value.startsWith("*") ? html`<td class="cursor">${value.slice(1)}</td>` : html`<td>${value}</td>`);
  return html`<li>
<table class="pane"><caption>${title}</caption>
<thead><tr>${columns.map((name) => (name ? html`<th scope="col">${name}</th>` : html`<td></td>`))}</tr></thead>
<tbody>${rows.map(([number, ...values]) => html`<tr><th scope="row">${number}</th>${values.map(cell)}</tr>`)}</tbody></table>
<p>${text}</p>
</li>`;
}

const structure = html`<section id="structure">
<h2>Songs, chains and phrases</h2>
<p class="lead">The workflow comes from the Dirtywave M8, but you see the song, chain and phrase on one screen. The multitrack next to them shows all the notes as they play.</p>
<ol class="panes">
${pane("SONG", SONG_PANE, "A song has 4 tracks, one for each PICO-8 channel. Each row plays one chain per track, and you can mark the rows where the music loops or stops.")}
${pane("CHAIN 00", CHAIN_PANE, "A chain is a list of phrases. You can use the same phrase many times and transpose it.")}
${pane("PHRASE 01", PHRASE_PANE, "This is where you write the notes. A phrase has up to 32 steps, each with a pitch, an instrument, a volume and an effect.")}
</ol>
</section>`;

const EXPORTS = [
  ["PICO-8", ".p8, .p8.png", "It only writes the SFX and patterns you reserve for the project. Your code, graphics, map and other sounds don't change."],
  ["Picotron", ".p64", "One music file per tune. The phrases you don't use in a chain become sound effects."],
  ["C64", ".sng", "A GoatTracker song. The C64 has 3 voices, so you lose track 4."],
  ["Audio", ".ogg", "One Ogg Vorbis file per tune, with loop points your game engine can read."],
  ["Nekomata", ".lua", html`Songs for <a href="https://nekomata-engine.github.io/">Nekomata</a>, my game engine. It saves them in your game's folder.`],
];

const exportsAndImport = html`<section id="exports">
<h2>Exports</h2>
<dl class="exports">
${EXPORTS.map(([name, extension, text]) => html`<div><dt>${name} <span class="extension">${extension}</span></dt><dd>${text}</dd></div>`)}
</dl>
<p>Some things can't be exported to Picotron, the C64 or Nekomata. The log tells you what's missing. <a href="manual.html#export">Read more about the exports</a></p>
</section>
<section id="import">
<h2>Import</h2>
<p>You can import the music from a <code>.p8</code> or <code>.p8.png</code> cart, or from a MIDI file.</p>
</section>`;

const fit = html`<section id="fit">
<div class="columns">
<div><h2>Who it's for</h2>
<p>It's for people who make PICO-8 games and want a bigger music editor. It's also a good fit if you're used to the M8 or other trackers, or if you want to use the same music in different engines.</p></div>
<div><h2>What it's not for</h2>
<p>It only plays PICO-8 sounds, so there are no samples or plugins. You can't use the mouse or a MIDI keyboard.</p></div>
</div>
</section>`;

export function frontPage({ version, tunes: list, screenshot }) {
  return page({
    file: "index.html",
    title: "pikutracker, a tracker for PICO-8 music",
    version,
    script: "player.js",
    body: html`${hero({ version, screenshot })}${tunes(list)}${structure}${exportsAndImport}${fit}`,
  });
}

export function manualPage({ version, contents, body }) {
  const link = ({ id, text }) => html`<a href="#${id}">${text}</a>`;
  const entries = contents.map((entry) => html`<li>${link(entry)}${entry.parts.length > 0 && html`<ul>${entry.parts.map((part) => html`<li>${link(part)}</li>`)}</ul>`}</li>`);
  return page({
    file: "manual.html",
    title: "pikutracker manual",
    version,
    body: html`<div class="manual"><nav class="contents" aria-label="Contents"><ul>${entries}</ul></nav><article class="prose">${body}</article></div>`,
  });
}

export function changelogPage({ version, versions }) {
  return page({
    file: "changelog.html",
    title: "pikutracker changelog",
    version,
    body: html`<article class="prose"><h1>Changelog</h1>${versions.map(({ name, body }) => html`<h2 id="${name}">${name}</h2>${body}`)}</article>`,
  });
}
