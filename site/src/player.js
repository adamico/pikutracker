const players = [...document.querySelectorAll(".player")];
let context;
let playing;

function stop() {
  if (!playing) return;
  const { source, button, bar, frame } = playing;
  playing = undefined;
  cancelAnimationFrame(frame);
  source.onended = null;
  source.stop();
  button.textContent = "Play";
  bar.value = 0;
}

function positionAt(elapsed, { loop, loopStart, loopEnd }) {
  if (!loop || elapsed < loopEnd) return elapsed;
  return loopStart + ((elapsed - loopStart) % (loopEnd - loopStart));
}

function showPosition() {
  const { source, bar, startedAt } = playing;
  bar.value = positionAt(Math.max(0, context.currentTime - startedAt), source) / source.buffer.duration;
  playing.frame = requestAnimationFrame(showPosition);
}

async function decoded(player) {
  const response = await fetch(player.dataset.audio);
  if (!response.ok) throw new Error(`${response.status}`);
  return context.decodeAudioData(await response.arrayBuffer());
}

async function play(player, button, bar) {
  stop();
  context ??= new AudioContext();
  await context.resume();
  player.buffer ??= await decoded(player);
  stop();
  const source = context.createBufferSource();
  source.buffer = player.buffer;
  const { loopStart, loopEnd } = player.dataset;
  if (loopEnd) Object.assign(source, { loop: true, loopStart: Number(loopStart), loopEnd: Number(loopEnd) });
  source.onended = stop;
  source.connect(context.destination);
  source.start();
  button.textContent = "Stop";
  playing = { player, source, button, bar, startedAt: context.currentTime };
  showPosition();
}

for (const player of players) {
  const button = player.querySelector("button");
  const bar = player.querySelector("progress");
  const problem = player.querySelector(".problem");
  player.hidden = false;
  button.addEventListener("click", async () => {
    if (playing?.player === player) {
      stop();
      return;
    }
    problem.textContent = "";
    button.disabled = true;
    try {
      await play(player, button, bar);
    } catch {
      problem.textContent = "This browser could not play the Tune, which is an Ogg Vorbis file.";
    } finally {
      button.disabled = false;
      button.focus();
    }
  });
}
