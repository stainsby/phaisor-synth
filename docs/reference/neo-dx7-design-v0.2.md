# Neo-DX7: A Phase-Modulation Synthesis Engine on Quintic Hermite Waveforms

**Design document — v0.2**

Written by Sam Stainsby before the project began.

---

## 1. Design thesis

The DX7 made two choices forced on it by 1983 hardware, not by the physics of sound:

1. **Sine-only operators** — analytically clean for FM sideband prediction, and cheap as a quarter-period table plus symmetry.
2. **Table-driven, log-domain evaluation** — a fast hardware multiplier was unaffordable, so the chip stored a 1024-point quarter log-sine table and two exponential tables, turning amplitude scaling into an addition. (Sources: Ken Shirriff's die-level reverse engineering of the YM21280 OPS chip at righto.com, parts I–IV; corroborated independently by the ajxs.me *Yamaha DX7 Technical Analysis*. Both primary-quality — die photographs and instruction traces — and mutually consistent.)

Neither constraint applies now. This design keeps the DX7's *musical* architecture — six operators, phase modulation, per-operator envelopes — and replaces both implementation choices:

- Operators carry **arbitrary C² periodic waveforms** defined by quintic Hermite control points.
- Output is computed by **exact evaluation of the composed operator function** at arbitrary real time, vectorized over the buffer, then oversampled and decimated.

The unifying idea: because hearing is bandlimited, the waveform you actually need to represent is *smooth*. A C² representation is not a compromise against an ideal square — it is a match to the perceptual equivalent of one. Smoothness is the design, not a limitation of it.

---

## 2. Waveform representation

### 2.1 Basis

Quintic Hermite on $u \in [0,1]$, ordered $(p_0, p'_0, p''_0, p_1, p'_1, p''_1)$:

$$
\begin{aligned}
h_0 &= 1-10u^3+15u^4-6u^5 & h_3 &= 10u^3-15u^4+6u^5\\
h_1 &= u-6u^3+8u^4-3u^5 & h_4 &= -4u^3+7u^4-3u^5\\
h_2 &= \tfrac12 u^2-\tfrac32 u^3+\tfrac32 u^4-\tfrac12 u^5 \quad & h_5 &= \tfrac12 u^3-u^4+\tfrac12 u^5
\end{aligned}
$$

On segment $k$ over $[t_k, t_{k+1}]$ with $h_k = t_{k+1}-t_k$, $u = (t-t_k)/h_k$:

$$
f(t) = \mathbf{h}(u) \cdot \mathbf{c}_k, \qquad
\mathbf{c}_k = \big(v_k,\; h_k d_k,\; h_k^2 s_k,\; v_{k+1},\; h_k d_{k+1},\; h_k^2 s_{k+1}\big)
$$

### 2.2 Constraint integrals

$$
\mathbf{w} = \int_0^1 \mathbf{h}\,du = \left(\tfrac12,\ \tfrac1{10},\ \tfrac1{120},\ \tfrac12,\ -\tfrac1{10},\ \tfrac1{120}\right)
$$

$$
G_{ij} = \int_0^1 h_i h_j\,du =
\begin{pmatrix}
\frac{181}{462} & \frac{311}{4620} & \frac{281}{55440} & \frac{25}{231} & -\frac{151}{4620} & \frac{181}{55440}\\[2pt]
& \frac{52}{3465} & \frac{23}{18480} & \frac{151}{4620} & -\frac{19}{1980} & \frac{13}{13860}\\[2pt]
& & \frac{1}{9240} & \frac{181}{55440} & -\frac{13}{13860} & \frac{1}{11088}\\[2pt]
& & & \frac{181}{462} & -\frac{311}{4620} & \frac{281}{55440}\\[2pt]
& & & & \frac{52}{3465} & -\frac{23}{18480}\\[2pt]
& & & & & \frac{1}{9240}
\end{pmatrix}
$$

Then exactly, over one period:

$$
\text{DC} = \sum_k h_k\,\mathbf{c}_k\!\cdot\!\mathbf{w},
\qquad
\text{MS} = \sum_k h_k\,\mathbf{c}_k^{\mathsf T} G\,\mathbf{c}_k
$$

Both verified symbolically and against fine quadrature to machine precision.

### 2.3 The 4N manifold

| Group | Symbol | Dim | Under scaling |
|---|---|---|---|
| Knot times | $\boldsymbol\tau = (t_1 \dots t_N)$ | $N$ | invariant |
| Amplitudes | $\boldsymbol a = (d_0, s_0, v_1, d_1, s_1, \dots)$ | $3N+2$ | homogeneous |

$$
\mathbf q(\boldsymbol\tau)\cdot\boldsymbol a = 0 \quad\text{(linear, homogeneous)}
$$
$$
\boldsymbol a^{\mathsf T} M(\boldsymbol\tau)\,\boldsymbol a = \sigma^2 \quad\text{(quadratic, homogeneous, } M \succ 0)
$$

With $B(\boldsymbol\tau)$ a basis for $\ker\mathbf q$ and $B^{\mathsf T} M B = LL^{\mathsf T}$:

$$
\boxed{\ \boldsymbol a = \sigma\, B\, L^{-\mathsf T}\,\hat{\boldsymbol n}, \qquad \hat{\boldsymbol n} \in S^{3N}\ }
$$

**Total: $N + 3N = 4N$.** Constraints hold by construction for *any* $\boldsymbol\tau$ and *any* unit $\hat{\boldsymbol n}$.

### 2.4 Two properties that pay for the parametrisation

**Constant-power morphing.** Since the constraints hold everywhere on $\{\boldsymbol\tau\} \times S^{3N}$, every path stays DC-free and RMS-constant. Interpolate $\boldsymbol\tau$ linearly and $\hat{\boldsymbol n}$ by slerp: exactly constant power at every intermediate point. Naive waveform interpolation sags in RMS wherever the endpoints are partially out of phase. This is wavetable morphing without the loudness lurch, as a property of the coordinates rather than a correction applied afterwards.

**Isometry.** Substituting into the mean-square form:

$$
\|f_1 - f_2\|_{L^2} = \sigma\,\|\hat{\boldsymbol n}_1 - \hat{\boldsymbol n}_2\|
$$

*exactly* — verified numerically to six significant figures at multiple $\tau$. The whitening makes $\hat{\boldsymbol n}$-space isometric to waveform $L^2$ space. This is what makes uniform sliders ergonomically correct (§2.6).

Caveat: $L^2$ distance is not perceptual distance. It is a defensible, measurable proxy, not a psychoacoustic one.

### 2.5 The N = 1 case (initial experiment)

**One interior point. 4 free parameters.** Raw: $\tau, d_0, s_0, v_1, d_1, s_1$ (6), minus DC, minus scale.

The continuity problem of §2.7 does not arise — solve the DC equation for $v_1$ directly. With $\boldsymbol a = (d_0, s_0, v_1, d_1, s_1)$ and free coordinates $(d_0, s_0, d_1, s_1)$:

$$
B(\tau) = \begin{pmatrix} 1&0&0&0\\ 0&1&0&0\\ \alpha&\beta&-\alpha&\beta\\ 0&0&1&0\\ 0&0&0&1 \end{pmatrix},
\qquad
\alpha = -\frac{2\tau-1}{5},\quad \beta = -\frac{\tau^3+(1-\tau)^3}{60}
$$

Polynomial in $\tau$, manifestly continuous, no SVD. Then $M(\tau) = h_A A_A^{\mathsf T} G A_A + h_B A_B^{\mathsf T} G A_B$ with the obvious selector matrices, Cholesky $B^{\mathsf T} M B = LL^{\mathsf T}$, and $\hat{\boldsymbol n} \in S^3$.

Verified end to end: DC ≈ $10^{-13}$, RMS = 1.000000 across random $(\tau, \hat{\boldsymbol n})$.

**Shape.** The N=1 waveform starts at zero with slope $d_0$ and curvature $s_0$, reaches $v_1$ at $\tau$, returns to zero at 1. $\tau$ is effectively a skew or duty-cycle control.

### 2.6 Slider mapping

Four sliders in $[0,1]$.

**Sliders 2–4 → $\hat{\boldsymbol n} \in S^3$.** Use Shoemake's uniform quaternion map (Shoemake, *Graphics Gems III*, 1992):

$$
\hat{\boldsymbol n} = \big(\sqrt{1-u_1}\sin 2\pi u_2,\ \sqrt{1-u_1}\cos 2\pi u_2,\ \sqrt{u_1}\sin 2\pi u_3,\ \sqrt{u_1}\cos 2\pi u_3\big)
$$

Closed form, uniform on $S^3$. Combined with the §2.4 isometry, **equal slider travel gives equal $L^2$ waveform change**. That is a principled definition of ergonomic spacing, not a tuned heuristic.

*Measured — crest factor across the sphere:*

| $\tau$ | 5th | 25th | 50th | 75th | 95th | 99th | max |
|---|---|---|---|---|---|---|---|
| 0.10 | 1.59 | 1.78 | 2.08 | 2.54 | 3.44 | 3.74 | 3.9 |
| 0.30 | 1.64 | 1.84 | 2.04 | 2.30 | 2.66 | 2.79 | 2.9 |
| 0.50 | 1.65 | 1.83 | 1.98 | 2.13 | 2.30 | 2.43 | 2.5 |

(4000 uniform samples per row; sine ≈ 1.41 for reference.) Peak stays under 4× RMS everywhere. **No regions of the sphere need to be avoided** — uniform coverage is safe, and headroom allocation can assume a crest factor of ~4 worst case.

**Slider 1 → $\tau$.** Measured spectral centroid at fixed $\hat{\boldsymbol n}$:

| $\tau$ | 0.02 | 0.05 | 0.10 | 0.20 | 0.30 | 0.40 | 0.50 |
|---|---|---|---|---|---|---|---|
| centroid | 3.53 | 3.73 | 3.52 | 3.04 | 2.46 | 2.09 | 1.90 |

The response **saturates below $\tau \approx 0.1$** — 0.02 and 0.10 are near-indistinguishable. So the outer ~10% each side is wasted travel and the warp should *expand* the ends, not compress them:

$$
\tau(x) = \tfrac12\left(1 + \frac{\sinh\!\big(k(2x-1)\big)}{\sinh k}\right), \qquad k \approx 1.5
$$

clamped to $[0.02, 0.98]$. This gives fine resolution across the active band 0.1–0.9 and moves quickly through the saturated ends.

**Evidence level: weak.** Single fixed $\hat{\boldsymbol n}$, one metric, no listening test. The direction of the warp is the useful finding; $k$ needs tuning by ear.

**Sign degeneracy.** $\hat{\boldsymbol n}$ and $-\hat{\boldsymbol n}$ produce exactly inverted waveforms (verified: difference identically zero). Standalone these are indistinguishable, so $S^3$ double-covers the perceptually distinct set. In PM and mixing contexts the sign does matter, so the double cover is retained rather than quotiented out — but expect the sliders to visit "the same" waveform twice.

### 2.7 Continuous kernel basis (N > 1 only)

$\ker\mathbf q$ tilts as $\boldsymbol\tau$ moves, so $B$ must move with it. Generic routines (`svd`, `null_space`) return *a* basis with no continuity guarantee — sign flips and axis swaps between neighbouring $\boldsymbol\tau$ cause the same $\hat{\boldsymbol n}$ to map to a different waveform after a hair's change in $\tau$, tearing any morph.

For N > 1, build $B$ by Householder: normalise $\mathbf q$, construct the reflector mapping it to $e_1$, take the remaining columns. Continuous except at the reflector's sign-choice branch, which is handled by choosing the sign that avoids cancellation.

For N = 1 this section is moot — see §2.5.

---

## 3. Operator model

### 3.1 From sine to arbitrary carrier

With general periodic carrier $C$ and modulator $M$, both unit-RMS:

$$
y(t) = C\big(\omega_c t + I\,M(\omega_m t)\big)
$$

Expanding $C(\phi) = \sum_p c_p e^{ip\phi}$ and then the residual exponential:

$$
y(t) = \sum_{p,q} c_p\, b_{p,q}\; e^{i(p\omega_c + q\omega_m)t}, \qquad b_{p,q} = J_q(pI) \text{ for sine } M
$$

**The critical term is $pI$, not $I$.** Carrier harmonic $p$ experiences an effective modulation index of $p$ times nominal. A carrier with energy out to harmonic $P$ sprays sidebands as if driven at index $PI$:

$$
BW \approx 2\big(PI + \sqrt{PI} + 1\big)\,\omega_m
$$

This is the quantitative reason Yamaha stayed with sines. Rich operators do not merely sound brighter — they multiply bandwidth by the carrier's harmonic order.

**Design implication.** Expose an effective-index readout ($PI$) in the editor so the cost is visible while patching, and use it to drive the oversampling recommendation (§4.3).

### 3.2 Operator levels in RMS terms

Operator waveforms are unit-RMS by construction, so an operator's level *is* its RMS amplitude, and as a modulator its level *is* the modulation index in RMS terms. Cleaner than the DX7, where level meant something subtly different by role and peak/RMS drift was implicit. Practical effect: perceived brightness per unit index stays consistent across different operator waveforms.

### 3.3 Algorithm graph — not a fixed 32

Silicon forced Yamaha into 32 hardwired routings. There is no such constraint here.

**Representation.** A patch carries a 6×6 adjacency matrix over operators plus a carrier mask. Any DAG is legal. At patch load, topologically sort; reject cycles (see §4.2).

**Keep the 32 as presets.** They are a well-explored and musically validated subset, and they give new users a familiar starting point. They become bookmarks in a larger space rather than the boundary of it.

**UI consequence.** Graph editing needs a real interface — this is the main new surface area the freedom costs. A node-and-edge editor with the 32 classics as one-click presets is the minimum.

### 3.4 Retained from the DX7

- 6 operators, per-operator envelope generators
- Fixed vs ratio frequency modes
- Operator on/off and level per algorithm node

---

## 4. Exact evaluation engine

### 4.1 The composed-function view

Treat the algorithm graph as a single closed-form function of continuous time. For output time $t$, walk backwards: each carrier's phase argument is a function of its modulators' outputs, recursively to the leaves.

$$
y(t) = \Phi\big(t;\ \boldsymbol\theta\big)
$$

One exact evaluation per query point. No phase-register quantisation, no table interpolation error, no accumulated drift.

### 4.2 Vectorized evaluation

Evaluation is over a **time vector**. For an oversampled block $\mathbf t \in \mathbb R^{B \cdot R}$:

```
for each operator in topological order:
    phi   = wrap(omega * t + modulator_output)   # elementwise
    idx   = searchsorted(knot_t, phi)            # gather
    u     = (phi - knot_t[idx]) / h[idx]         # elementwise
    out   = hermite_basis(u) @ coeffs[idx]       # batched matvec
    out  *= envelope(t)                          # elementwise
```

Everything is elementwise or a gather — maps directly onto SIMD, GPU, or a tensor framework, and shares kernel shape with the training-time evaluation in §6.

**No feedback paths in v1.** On the DX7, feedback routes an operator's output into its own phase input, and it is how the machine produces saw-like and eventually noisy spectra from sines. That historical purpose is already served here by arbitrary operator waveforms. What feedback uniquely provides — the chaotic, genuinely aperiodic regime at high settings — costs the architecture its main advantage, because $y(t)$ depending on $y(t-\delta)$ forces sequential per-sample computation and kills vectorisation along that path. Cycles in the patch graph are therefore rejected at load. Revisit only if the noise character is missed in practice.

### 4.3 Oversampling and aliasing

Exact evaluation does not eliminate aliasing — the modulated signal has unbounded bandwidth in principle, and sampling it, however exactly, still folds. What exact evaluation buys is that the standard fix is cheap and unconstrained, because you can query at any real $t$.

**Selectable: 1× (none), 2×, 4×, 8×, 16×.** Default 8×.

- **1× is a character setting, not a quality setting.** With rich operators it will alias audibly. Label it accordingly in the UI (e.g. "raw / lo-fi") rather than presenting it as the cheap end of a quality ramp.
- **8× is the sane default** for typical patches.
- **16×** for the high-$P$, high-$I$ corner identified by §3.1.

Use the effective-index readout to suggest a setting rather than leaving it blind:

$$
R \gtrsim \frac{P\,\omega_c + (PI + \sqrt{PI} + 1)\,\omega_m}{\pi f_s}
$$

Decimate with a polyphase FIR designed for stopband attenuation below the intended noise floor (≈ −100 dB for 24-bit output). Residual aliasing is pushed below audibility, not removed; the difference from the DX7 is that this is now a compute-budget decision rather than fixed silicon.

---

## 5. Perceptual bandlimiting

Weight each harmonic by audibility rather than a hard Nyquist cutoff:

1. Compute each harmonic's level at its frequency.
2. Compare against the absolute threshold of hearing / equal-loudness contour (ISO 226 — note the standard has been revised; check the current edition rather than a cached copy).
3. Discard harmonics below threshold.

Applied to an ideal square: flat plateaus, rounded corners, mild Gibbs ringing — gentler than a brick-wall cutoff would give, because the weighting follows the ear's sensitivity peak around 3–4 kHz rather than a cliff.

**Use 1 — training targets (§6).** Puts targets inside the decoder's reachable function class, so the network is not asked to approximate a discontinuity it structurally cannot reach and then penalised for the miss.

**Use 2 — patch design.** Perceptually-filtered square, saw and pulse become natural starting presets, and they are cheap for the engine because their spectra already roll off.

---

## 6. Parameter-learning network

### 6.1 Structure

```
audio (single cycle or spectrum)
    → encoder
    → (tau, n_hat) ∈ R^N × S^{3N}
    → structured decoder (§2.3, §2.5)
    → rendered waveform
    → loss against perceptually-filtered target
```

The decoder is fixed and differentiable. The network cannot leave the manifold, so DC-free and RMS-normalised are structural guarantees, not penalty terms competing with the reconstruction objective.

At N=1 the encoder emits 4 numbers. Small enough to debug the whole pipeline end to end quickly.

### 6.2 Differentiability notes

- **Knot times.** The rendered waveform is differentiable in $\boldsymbol\tau$ — moving a knot moves both segments' shared endpoint and C² matching keeps the composite smooth. But `searchsorted` returns an integer index with zero gradient, so compute $u = (\phi - t_{\text{idx}})/h_{\text{idx}}$ from **gathered tensors**, not detached constants, or the $\partial/\partial\boldsymbol\tau$ path silently vanishes and knots train as if frozen. This is the most likely implementation bug in the whole project.
- **Ordering (N > 1).** Emit positive gaps through softmax-then-cumsum so knot times stay ordered and distinct, keeping $M(\boldsymbol\tau)$ well-conditioned. Coincident knots send $h_k \to 0$ and blow up the $h_k^{-1}$ scalings. Not an issue at N=1.
- **Sphere output.** Emit $\mathbb R^{3N+1}$ and normalise.

### 6.3 Loss

Time-domain MSE on a periodic waveform is phase-brittle and perceptually poor. Use multi-resolution STFT magnitude loss plus a phase-coherence term. Closest published relative: DDSP (Engel et al., ICLR 2020) — differentiable synthesis with a structured decoder and multi-scale spectral loss; its failure modes are already documented, worth reading before building the loss.

Perceptual pre-filtering (§5) already does much of the work a bespoke perceptual loss would, by removing the high-frequency content squared error would over-weight. Keep the filter identical between training and evaluation, and be explicit that the target is the perceptual equivalent, not the ideal waveform.

---

## 7. Approximation limits — stated honestly

A C² waveform has Fourier coefficients decaying at least as $1/k^3$; with the piecewise-quintic structure (a jump in the third derivative at knots) the tail goes as $1/k^4$. An ideal square decays as $1/k$.

**An ideal square is unreachable at any $N$.** That is a property of the function class, not of the control-point budget.

This is not the practical constraint it first appears:

- Clustering control points at each corner (≈3 per corner, estimated) reproduces the low and mid odd harmonics that carry the character.
- The unmatched harmonics are the very high ones, largely inaudible and deliberately discarded anyway to avoid aliasing.
- Against a *perceptually-filtered* square (§5) the target is smooth and the mismatch largely disappears.

The gap lives almost entirely where nobody can hear. That alignment is the reason for choosing quintic C².

**Unverified:** the "3 per corner" figure is an estimate. A least-squares fit of the decoder to a perceptually-filtered square across a range of $N$, reporting relative L² error, would settle it — but this is now deferred, since N=1 is the agreed starting point and the question only becomes live when scaling up.

---

## 8. Open questions and risks

| Item | Status | Note |
|---|---|---|
| N for the initial experiment | **Settled: N = 1** | 4 parameters; explicit $B(\tau)$, no SVD needed |
| Slider → $\hat{\boldsymbol n}$ | **Settled: Shoemake** | Uniform on $S^3$; isometry makes this ergonomically correct |
| Slider → $\tau$ warp | Proposed, weakly evidenced | sinh warp, $k\approx1.5$; direction measured, $k$ needs listening tests |
| Crest factor across sphere | **Measured: max ≈ 3.9** | No dead zones; assume 4× for headroom |
| Algorithm graph | **Settled: arbitrary DAG** | 32 classics retained as presets; needs a graph editor |
| Oversampling | **Settled: 1/2/4/8/16** | Default 8; 1× labelled as character, not quality |
| Feedback | **Omitted from v1** | Breaks vectorisation; purpose largely served by rich waveforms |
| Continuous $\ker\mathbf q$ | Moot at N=1 | Householder needed only when scaling to N > 1 |
| Patch import | **Dropped** | — |
| CPU cost per voice | **Unknown** | The significant open risk — see below |

**The cost question.** The DX7 achieved 16-voice polyphony with dedicated silicon doing table lookups. This design does substantially more arithmetic per sample and multiplies it by $R$. Vectorisation makes it plausible on modern hardware, but the polyphony target should be set after profiling, not before. At 16× oversampling in particular, the arithmetic per output sample is orders of magnitude above the original.

---

## 9. Build order

1. **Waveform layer at N=1.** Basis, $\mathbf w$, $G$, explicit $B(\tau)$, Cholesky, Shoemake map. Unit-test DC and RMS against quadrature. *(Done in prototype — DC ≈ 1e-13, RMS = 1.000000.)*
2. **Morph test.** Verify constant RMS along an interpolation path. Fast, decisive check on the coordinates.
3. **Slider ergonomics.** Build the 4-slider UI, tune the $\tau$ warp by ear, confirm the crest-factor bound holds in practice.
4. **Single-operator vectorized renderer** with selectable oversampling. Measure the aliasing floor at each setting to validate the 1×-as-character decision.
5. **Full 6-operator DAG engine** with envelopes and a graph editor, 32 classics as presets.
6. **Encoder and training loop.** Depends on a working differentiable decoder, so it comes last.

Steps 1–3 are cheap and answer the questions that would invalidate the rest.
