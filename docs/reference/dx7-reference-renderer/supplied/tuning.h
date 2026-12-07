/*
 * Written for this project, 2026-08-14. Not Dexed's file of the same name.
 *
 * Dexed's own tuning.cc and tuning.h carry no licence header and reach into a separate
 * microtuning library and a user-interface framework, so they are not used here. This
 * stands in their place and provides standard tuning only, from the two constants the
 * engine documents: a base of 50,857,777 and a step of one twelfth of 2^24 per semitone.
 *
 * The engine calls midinote_to_logfreq(note) and expects a pitch in the same fixed-point
 * log form it uses everywhere: 2^24 units to a doubling, so one semitone is 2^24 / 12.
 */

#ifndef __SYNTH_TUNING_H
#define __SYNTH_TUNING_H

#include "synth.h"
#include <memory>
#include <string>

class TuningState {
public:
    virtual ~TuningState() { }

    // (1 << 24) * (log2(440) - 69/12), the pitch of MIDI note 0.
    virtual int32_t midinote_to_logfreq(int midinote) {
        const int32_t base = 50857777;
        const int32_t step = (1 << 24) / 12;
        return base + step * midinote;
    }

    virtual bool is_standard_tuning() { return true; }
    virtual int scale_length() { return 12; }
    virtual std::string display_tuning_str() { return "Standard Tuning"; }
};

inline std::shared_ptr<TuningState> createStandardTuning() {
    return std::make_shared<TuningState>();
}

#endif
