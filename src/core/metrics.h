// Self-play quality measures after Browne & Maire, "Evolutionary Game Design"
// (IEEE TCIAIG 2010), carried over from two players to N teams: the "loser" of
// the paper becomes the strongest rival of the eventual winner, and a move
// becomes one sample of the match.
#ifndef METRICS_INCLUDED
#define METRICS_INCLUDED
#include "games.h"

enum { LEAD_SAMPLES = 100 };

typedef struct {
    bool decided;                   // someone reached the target
    int winner;                     // team, or -1
    int teams;
    float seconds;
    float lead[LEAD_SAMPLES + 1];   // eval of the winner minus the best rival
    int leader_changes;
    float idle;                     // share of player time spent unable to act
    float winner_share;             // winner's score / total score
} MatchTrace;

typedef struct {
    int matches;
    float completion;               // eq. 2
    float duration;                 // eq. 3
    float drama;                    // eq. 4
    float uncertainty;              // eq. 5
    float uncertainty_late;         // eq. 5 over the second half
    float lead_changes;             // per match; correlated negatively in the paper
    float killer_moves;             // proxy: largest single jump of the lead
    float permanence;               // proxy: how much of a gain survives the next rival reply
    float seconds, idle;
    float seat_bias;                // worst deviation of a team's win rate from fair, in std errors
    float win_rate[MAX_SEATS];
    float balance;                  // 1: every team wins equally often, 0: one team wins everything
} Quality;

MatchTrace play_match(GameId id, uint32_t seed, int seats, const GameRules *rules, const float skill[MAX_SEATS]);
Quality quality_of(const MatchTrace *m, int count, float preferred_seconds);

// Mean of completion, duration, late uncertainty, permanence, balance and steadiness of
// the lead. The paper publishes no fitted weights, so the equal weights are ours.
float quality_index(const Quality *q);
#endif
