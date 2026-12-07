/*
  The performance settings: Concert tuning, pitch bend, the mod wheel, Glide, Polyphony and
  Oversampling. Each is a setting of the instrument rather than of the patch. What each reads, and
  which of them currently changes nothing, are the instrument's answers; the page shows them, greys
  out what is idle and works out neither.

  implements: CAP.UI.PERFORMANCE.SETTINGS
  implements: CAP.UI.PERFORMANCE.INSTRUMENT
  implements: CAP.UI.SETUP.RATES
  uses: CAP.UI.DIAL.DRAW
  uses: CAP.UI.BUTTON.PRESS
  uses: CAP.UI.BUTTON.LIT
*/

import { choiceBands, plainBands, settingBands } from "./bands.js";
import { buttonRun, light, nameTheChoice, nameTheRun, pictureButton, pressed } from "./buttons.js";
import { dial, dimDial, paintDial } from "./dial.js";
import * as Dials from "./dials.js";
import { byId, withReason } from "./elements.js";
import { act, constants, current } from "./instrument.js";

/** @import { Label, View } from "../../types/page.js" */

/**
 * The instrument takes these by position (`perform.dials[part]`), so the order is its
 * own. Concert tuning is drawn in the settings menu; the others beside the controls they belong to.
 * @type {Label[]}
 */
const PERFORM_DIALS = [
  {
    name: "Concert tuning",
    explains:
      "Master tuning: the frequency of A4, the A above middle C. It changes the frequency of every operator, fixed-frequency operators included.",
    family: "push",
  },
  { name: "Range", explains: "Pitch bend range in semitones each way", family: "push" },
  {
    name: "Step",
    explains:
      "Pitch bend step in semitones. 0 is a continuous bend; above 0 the bend is quantised in steps and spans an octave each way, whatever Range says.",
    family: "push",
  },
  { name: "Mod depth", explains: "Mod wheel depth", family: "push" },
];
const PERFORM = { tuning: 0, range: 1, step: 2, modDepth: 3 };

/** @type {Label} */
const GLIDE_TIME = { name: "Glide time", explains: "Glide time per octave", family: "speed" };
/** @type {Label} */
const POLYPHONY = {
  name: "Polyphony",
  explains: "Maximum number of voices. Higher settings use more CPU.",
  family: "loud",
};

/* The mod wheel's destinations, in the instrument's numbering: a pitch-modulated sine, an
   amplitude-modulated sine and a speaker, so that each picture says which kind of modulation the
   wheel brings in. Each wave is drawn from the arithmetic it pictures, at three and a half cycles,
   which reads as a wave rather than a zigzag at this size. */
const DESTINATION_PICTURES = [
  '<svg class="icon big" viewBox="0 0 24 24"><path class="l" d="M2.6 12.0 L3.0 8.0 L3.5 5.6 L3.9 5.9 L4.3 8.4 L4.7 12.2 L5.2 15.7 L5.6 18.0 L6.0 18.6 L6.4 17.6 L6.9 15.7 L7.3 13.3 L7.7 11.0 L8.2 9.1 L8.6 7.6 L9.0 6.6 L9.4 5.9 L9.9 5.6 L10.3 5.4 L10.7 5.4 L11.1 5.5 L11.6 5.6 L12.0 5.7 L12.4 5.9 L12.9 6.2 L13.3 6.5 L13.7 7.0 L14.1 7.7 L14.6 8.6 L15.0 9.8 L15.4 11.3 L15.8 13.1 L16.3 15.0 L16.7 16.9 L17.1 18.2 L17.6 18.6 L18.0 17.6 L18.4 15.2 L18.8 11.8 L19.3 8.3 L19.7 5.8 L20.1 5.6 L20.5 7.9 L21.0 11.8 L21.4 15.9"/></svg>',
  '<svg class="icon big" viewBox="0 0 24 24"><path class="l" d="M2.6 12.0 L3.0 11.6 L3.5 11.2 L3.9 10.9 L4.3 10.6 L4.7 10.6 L5.2 11.0 L5.6 11.7 L6.0 12.7 L6.4 14.0 L6.9 15.1 L7.3 15.8 L7.7 15.9 L8.2 15.1 L8.6 13.4 L9.0 11.2 L9.4 8.9 L9.9 6.9 L10.3 5.7 L10.7 5.7 L11.1 7.0 L11.6 9.2 L12.0 12.0 L12.4 14.8 L12.9 17.0 L13.3 18.3 L13.7 18.3 L14.1 17.1 L14.6 15.1 L15.0 12.8 L15.4 10.6 L15.8 8.9 L16.3 8.1 L16.7 8.2 L17.1 8.9 L17.6 10.0 L18.0 11.3 L18.4 12.3 L18.8 13.0 L19.3 13.4 L19.7 13.4 L20.1 13.1 L20.5 12.8 L21.0 12.4 L21.4 12.0"/></svg>',
  '<svg class="icon big" viewBox="0 0 24 24"><path class="l" d="M4 9h4l5-4v14l-5-4H4z"/>' +
    '<path class="l" d="M16.5 8.8a4.6 4.6 0 0 1 0 6.4"/>' +
    '<path class="l" d="M19 6.2a8.2 8.2 0 0 1 0 11.6"/></svg>',
];
/* What the wheel does at each destination, in the fewest words that are true. Volume's keeps a
   second clause: it is the only destination that can silence the instrument, at the bottom of the
   wheel's travel, where a player would look for a fault. The behaviour is in
   `docs/reference/dx7-performance-controls.md` and `Wheel::opened` in `crates/io/src/perform.rs`. */
const DESTINATION_EXPLAINS = [
  "LFO Pitch — vibrato",
  "LFO Level — tremolo",
  "Volume — wheel down is silence",
];
/* Why a destination the loaded patch cannot answer does nothing. It is greyed out but not
   disabled: the wheel's routing outlives the patch, so a player must be able to set it up before
   loading the patch that will answer it. */
const DESTINATION_IDLE = [
  "Inactive: this patch's Pitch sens is 0.",
  "Inactive: no operator has LFO depth above 0.",
  "",
];

/* Glide's modes after the first, which reads Off: two notes and what happens between them. A
   straight line is portamento, a staircase of three steps glissando, and a slur over either the
   legato form, which acts only while one key is held as the next goes down. */
const GLIDE_PICTURES = [
  undefined,
  '<svg class="icon wide" viewBox="0 0 34 20"><path class="thick" d="M5 16 L29 5"/></svg>',
  '<svg class="icon wide" viewBox="0 0 34 20"><path class="thick" d="M5 16 L29 5"/>' +
    '<path class="slur" d="M5 12 Q 17 -1 29 1"/></svg>',
  '<svg class="icon wide" viewBox="0 0 34 20"><path class="thick" d="M5 16h8v-4h8v-4h8"/></svg>',
  '<svg class="icon wide" viewBox="0 0 34 20"><path class="thick" d="M5 16h8v-4h8v-4h8"/>' +
    '<path class="slur" d="M5 12 Q 17 -1 29 1"/></svg>',
];

/**
 * Concert tuning, in the settings menu: cents either side of concert pitch, read in hertz as the
 * instrument works them out, and typed back in hertz. It fills from its middle, since concert pitch
 * is no tuning.
 */
function buildConcertTuning() {
  const box = byId("concert-tuning");
  box.replaceChildren();
  const [tuning, fine] = plainBands({
    get: () => current().perform.dials[PERFORM.tuning].setting,
    put: (value) => act("set_performance", { part: PERFORM.tuning, value }),
    least: current().perform.dials[PERFORM.tuning].lowest,
    most: current().perform.dials[PERFORM.tuning].highest,
    opensAt: 0.5,
    format: () => current().perform.tune_hertz,
    fillsFrom: 0.5,
  });
  dial(
    box,
    PERFORM_DIALS[PERFORM.tuning],
    [
      {
        ...tuning,
        typed: (hertz) => act("set_tuning_in_hertz", { hertz }),
      },
      fine,
    ],
    `perform-${PERFORM.tuning}`,
  );
}

/**
 * Pitch bend's Range and Step beside its switch, and the mod wheel's depth beside its
 * destinations. Range reads in semitones; Step is the DX7's own setting, whose jump is twelve
 * divided by how many whole steps of that size fit in an octave.
 */
function buildBendAndDepth() {
  const bend = byId("perform-dials");
  const depth = byId("mod-depth-dial");
  bend.replaceChildren();
  depth.replaceChildren();
  for (const part of [PERFORM.range, PERFORM.step, PERFORM.modDepth]) {
    dial(
      part === PERFORM.modDepth ? depth : bend,
      PERFORM_DIALS[part],
      settingBands({
        get: () => current().perform.dials[part].setting,
        put: (value) => act("set_performance", { part, value }),
        top: current().perform.dials[part].highest,
        opensAt: current().perform.dials[part].opens_at,
        format: part === PERFORM.range ? Dials.semitonesShown : Dials.wholeShown,
      }),
      `perform-${part}`,
    );
  }
}

/**
 * Glide time: how long portamento takes to travel an octave, stepping through the instrument's own
 * list. Its travel is places in the list rather than seconds, because the choices are spaced by
 * ratio and a dial linear in seconds would give half its travel to the last two.
 */
function buildGlideTime() {
  const box = byId("glide-time");
  box.replaceChildren();
  dial(
    box,
    GLIDE_TIME,
    choiceBands({
      place: () => current().glide_time,
      choose: (which) => act("set_glide_time", { which }),
      names: () => constants().glide_times.map(({ name }) => name),
      opensAt: 0,
      parse: (text) =>
        Dials.glideTimeTyped(
          text,
          constants().glide_times.map(({ seconds }) => seconds),
          constants().glide_times.map(({ name }) => name),
        ),
    }),
    "glide-time",
  );
}

/**
 * The mod wheel's destinations, as pictures on half-tile buttons: "Volume" does not fit one.
 * Each is independent of the others.
 */
function buildModDestinations() {
  const run = byId("mod-destinations");
  nameTheRun(run, "Mod wheel");
  run.replaceChildren(
    ...current().perform.destinations.map(({ name }, which) => {
      const chip = pictureButton(name, DESTINATION_PICTURES[which]);
      // Kept on the button, because greying it out appends a reason to its hover text.
      chip.dataset.explains = DESTINATION_EXPLAINS[which] ?? name;
      chip.title = chip.dataset.explains;
      chip.dataset.destination = String(which);
      chip.id = `mod-destination-${which}`;
      chip.addEventListener(
        "click",
        () =>
          void act("point_the_mod_wheel", {
            which,
            on: !current().perform.destinations[which].pointed_at,
          }),
      );
      return chip;
    }),
  );
}

/** Build the performance settings. */
export function buildPerformance() {
  buildConcertTuning();
  buildBendAndDepth();
  buildGlideTime();
  buildModDestinations();
}

/**
 * Glide's modes as a run of pictures, one lit; built once and lit afterwards, since rebuilding a
 * button under the pointer ends the press on it.
 * @param {View} view
 */
function paintGlide(view) {
  const run = byId("glide");
  const { glide_modes } = constants();
  if (run.childElementCount !== glide_modes.length) {
    nameTheRun(run, "Glide");
    run.replaceChildren(
      ...glide_modes.map((name, which) => {
        const button = pictureButton(name, GLIDE_PICTURES[which]);
        button.dataset.glide = String(which);
        button.id = `glide-mode-${which}`;
        button.addEventListener("click", () => void act("set_glide", { which }));
        return button;
      }),
    );
  }
  light(run, (button) => Number(button.dataset.glide) === view.glide);
  nameTheChoice("glide");
  paintDial("glide-time");
  dimDial("glide-time", GLIDE_TIME.explains, !view.glide_idle, "Inactive: Glide is off.");
}

/**
 * Light the destinations the wheel points at, and grey out any the loaded patch cannot answer.
 * @param {View} view
 */
function paintModDestinations(view) {
  const run = byId("mod-destinations");
  for (const chip of run.querySelectorAll("button")) {
    const which = Number(chip.dataset.destination);
    const reaches = !view.perform.destinations[which].idle;
    const explains = chip.dataset.explains ?? chip.dataset.name ?? "";
    chip.classList.toggle("dimmed", !reaches);
    chip.title = reaches ? explains : withReason(explains, DESTINATION_IDLE[which] ?? "");
  }
  light(run, (chip) => view.perform.destinations[Number(chip.dataset.destination)].pointed_at);
  nameTheChoice("mod-destinations");
}

/**
 * Put the instrument's answer into the performance settings.
 * @param {View} view
 */
export function paintPerformance(view) {
  PERFORM_DIALS.forEach((_label, part) => paintDial(`perform-${part}`));
  paintModDestinations(view);
  paintGlide(view);
  pressed("bend-on", view.perform.bend_on);
  dimDial(
    `perform-${PERFORM.range}`,
    PERFORM_DIALS[PERFORM.range].explains,
    !view.perform.bend_range_idle,
    view.perform.bend_on
      ? "Inactive: Step is set, so the bend spans an octave."
      : "Inactive: pitch bend is off.",
  );
  dimDial(
    `perform-${PERFORM.step}`,
    PERFORM_DIALS[PERFORM.step].explains,
    !view.perform.bend_step_idle,
    "Inactive: pitch bend is off.",
  );
  dimDial(
    `perform-${PERFORM.modDepth}`,
    PERFORM_DIALS[PERFORM.modDepth].explains,
    !view.perform.mod_idle,
    "Inactive: the mod wheel has no destination.",
  );
}

/**
 * Oversampling, a run of buttons reading the multiplier the instrument sends with each setting, the
 * full name and what the setting is for in each one's hover text; and Polyphony, a dial stepping
 * through the instrument's thirteen settings, which are not evenly spaced, so its travel is places
 * in the list.
 */
export function fillQualities() {
  const view = current();
  const run = byId("quality");
  buttonRun({
    into: "quality",
    names: constants().qualities,
    chosen: view.quality,
    picked: (which) => act("set_quality", { which }),
    shorten: (_name, which) => `×${constants().quality_factors[which]}`,
    explains: constants().quality_explains,
  });
  nameTheRun(run, "Oversampling");
  // A name a run driving the screen can press each by.
  for (const button of run.querySelectorAll("button")) {
    button.id = `quality-${button.dataset.which}`;
  }
  // Built once and painted afterwards, so that a drag on it is not ended by the redraw it causes.
  const polyphony = byId("polyphony");
  if (polyphony.childElementCount === 0) {
    dial(
      polyphony,
      POLYPHONY,
      choiceBands({
        place: () => current().polyphony,
        choose: (which) => act("set_polyphony", { which }),
        names: () => constants().note_counts.map(({ name }) => name),
        opensAt: view.note_counts_open_at,
        parse: (text) =>
          Dials.voicesTyped(
            text,
            constants().note_counts.map(({ voices }) => voices),
          ),
      }),
      "polyphony",
    );
  }
  paintDial("polyphony");
}
