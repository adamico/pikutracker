import { html, raw } from "./html.mjs";
import { REPOSITORY } from "./source.mjs";

const DESCRIPTION = "A keyboard-driven desktop tracker for writing PICO-8 music, with Exports to PICO-8, Picotron, the C64, audio files and Nekomata.";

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
<p>${version ? `pikutracker ${version}` : "Preview of the next release"}. Open source under <a href="${REPOSITORY}/blob/main/LICENSE-MIT">MIT</a> or <a href="${REPOSITORY}/blob/main/LICENSE-APACHE">Apache-2.0</a>. Found a problem? <a href="${REPOSITORY}/issues">Report it on GitHub</a>.</p>
<p>pikutracker is an independent project. It is not affiliated with or endorsed by Lexaloffle or Dirtywave, and it includes no PICO-8 code.</p>
</footer>
</body>
</html>
`;
}

const archive = (version) =>
  version ? `${REPOSITORY}/releases/download/v${version}/pikutracker-${version}-x86_64-linux.tar.gz` : `${REPOSITORY}/releases/latest`;

function hero({ version, screenshot }) {
  return html`<section class="hero">
<div>
<h1>Write PICO-8 music from the keyboard</h1>
<p class="lead">pikutracker is a desktop tracker with more room to compose than a Cart has. When the music is ready, Export it into your Cart.</p>
<p class="actions"><a class="button" href="${archive(version)}">Download for Linux</a> <a class="button quiet" href="manual.html">Read the manual</a></p>
<p class="note">${version && `Version ${version}, `}x86_64, needs ALSA. Free and open source.</p>
</div>
<img class="screen" src="images/song-chain-phrase.png" width="1280" height="720" alt="${screenshot}">
</section>`;
}

const clock = (seconds) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

function tune({ name, title, author, description, seconds, loop }) {
  const audio = `tunes/${name}.ogg`;
  return html`<article class="tune">
<img class="screen" src="tunes/${name}.png" width="${LANDSCAPE.width}" height="${LANDSCAPE.height}" loading="lazy" alt="${title} playing in pikutracker: the Phrase, Chain and Song panes beside the Multitrack.">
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
<p><a href="tunes/${name}.ptrk" download>Download the Project (.ptrk)</a> and open it with Ctrl+O to see how it is made. MIT or Apache-2.0, like the app.</p>
</div>
</article>`;
}

function tunes(list) {
  return html`<section id="tunes">
<h2>Hear it</h2>
<p class="lead">This is pikutracker's own Audio Export. The synth behind it is checked against recordings of real PICO-8.</p>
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
<h2>Song, Chain, Phrase</h2>
<p class="lead">The workflow is modelled on the Dirtywave M8. All three panes share one screen with the Multitrack, which lays out the Song in time as it plays.</p>
<ol class="panes">
${pane("SONG", SONG_PANE, "Rows of Chains on 4 Tracks, one per PICO-8 channel. Marks on a row loop or stop the music.")}
${pane("CHAIN 00", CHAIN_PANE, "A list of Phrases, each with its own transpose. Use a Chain as often as you like.")}
${pane("PHRASE 01", PHRASE_PANE, "Up to 32 Steps. Each is one PICO-8 note: pitch, instrument, volume and effect.")}
</ol>
</section>`;

const EXPORTS = [
  ["PICO-8", ".p8, .p8.png", "Writes only the SFX and Patterns the Project claims. The Cart's code, graphics, map and other sounds stay as they are."],
  ["Picotron", ".p64", "One music file per Tune, and unused Phrases as sound effects."],
  ["C64", ".sng", "A GoatTracker song. Tracks 1 to 3 play on the SID's 3 Voices, and Track 4 is not heard."],
  ["Audio", ".ogg", "One Ogg Vorbis file per Tune, with loop points a game engine can read."],
  ["Nekomata", ".lua", "Songs for the Nekomata game engine, written into your game's folder."],
];

const exportsAndImport = html`<section id="exports">
<h2>One Project, five Exports</h2>
<dl class="exports">
${EXPORTS.map(([name, extension, text]) => html`<div><dt>${name} <span class="extension">${extension}</span></dt><dd>${text}</dd></div>`)}
</dl>
<p>Picotron, C64 and Nekomata can't hold everything a Project can. Those Exports list each thing they had to leave out. <a href="manual.html#export">More about each Export</a></p>
</section>
<section id="import">
<h2>Start from what you have</h2>
<p>Import the music of a <code>.p8</code> or <code>.p8.png</code> Cart, or a Standard MIDI File, and carry on from there.</p>
</section>`;

const fit = html`<section id="fit">
<h2>Is it for you?</h2>
<div class="columns">
<div><h3>A good fit</h3>
<ul>
<li>You make PICO-8 games and have outgrown the built-in music editor.</li>
<li>You know the M8 or another tracker and want your hands to stay on the keys. An M8-style key preset is included.</li>
<li>You want one piece of music in several engines.</li>
</ul></div>
<div><h3>Not yet</h3>
<ul>
<li>There are no Windows or macOS builds.</li>
<li>There is no mouse editing. Everything is a key, and Ctrl+H lists them.</li>
<li>It plays PICO-8's sounds. It has no samples, plugins or MIDI keyboard input.</li>
</ul></div>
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
