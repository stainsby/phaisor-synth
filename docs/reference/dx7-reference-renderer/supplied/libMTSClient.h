/*
 * Written for this project, 2026-08-14. A stand-in, not the real library.
 *
 * The engine calls a microtuning client in exactly two places, and only to ask whether some
 * other program is currently supplying alternative tunings. Nothing here is, so the answer
 * is always no and the note-to-frequency call is never reached. Providing this rather than
 * the real library keeps the build to Apache-licensed engine files plus this project's own.
 */

#ifndef LIBMTSCLIENT_H
#define LIBMTSCLIENT_H

struct MTSClient { };

inline bool MTS_HasMaster(MTSClient *) { return false; }

inline double MTS_NoteToFrequency(MTSClient *, int, int) { return 0.0; }

#endif
