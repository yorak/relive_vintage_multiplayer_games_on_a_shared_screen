// Maze (Imlac PDS-1, MIT 1974). Mechanics follow Greg Thompson's MAZE.3 listing;
// one step is one 40 Hz display sync. See docs/FIDELITY.md.
#ifndef MAZE_INCLUDED
#define MAZE_INCLUDED
#include "core.h"

enum {
    MAZE_HZ = 40, MAZE_W = 16, MAZE_H = 32, MAZE_DEPTHS = 31,
    MAZE_SHOT_TICKS = 80,      // the original's "2 second delay to allow player to dodge it"
    MAZE_DEATH_TICKS = 80,     // the victim waits 80 syncs before re-entering
    MAZE_BLAST_TICKS = 60,     // others see "explosion to last 1 1/2 sec"
    MAZE_REPEAT_FIRST = 8, MAZE_REPEAT_NEXT = 3,
};
enum { NORTH, EAST, SOUTH, WEST };

typedef struct { int x, y, dir; } MazePose;
typedef struct { int ticks; MazePose from; } MazeShot; // ticks > 0: in flight

typedef struct {
    MazePose pose;              // what the rest of the maze sees
    int peek;                   // -1 left, 1 right, 0 none
    int dying;                  // ticks left of the explosion
    int killer;                 // seat that shot us last
    int score, deaths;
    int repeat;                 // ticks until a held move key repeats
    bool top_view;              // on joining, until the first move, and while the map key is held
    uint32_t held;
    MazeShot shot[MAX_SEATS];   // our pending shots, one per victim
} MazePlayer;

typedef struct {
    uint32_t seed, tick, events, rng;
    int seats;
    MazePlayer p[MAX_SEATS];
    int shooter, victim;        // of the last hit, marked ! and * in the score list; -1: none yet
} MazeState;

MazeState maze_init(uint32_t seed, int seats);
MazeState maze_step(MazeState s, const Pads *in);
Summary maze_summary(const MazeState *s);
Pad maze_bot(const MazeState *s, int seat, float skill);

bool maze_wall(int x, int y);
MazePose maze_ahead(MazePose p, int n);          // n squares forward, ignoring walls
MazePose maze_view(const MazePlayer *p);         // pose, or the peeked one
int maze_distance(MazePose from, MazePose to);   // squares if `to` is in view, else 0
#endif
