#include "sent_input.h"

SentInput sent;

MorkResult mork_core_walk(struct MorkCore *core, int8_t forward, int8_t strafe, uint16_t yaw, int16_t pitch,
                          uint8_t jump, uint8_t descend, uint8_t action, uint8_t grabbing, const uint8_t *hand,
                          const struct MorkBuild *build, const uint32_t *mode, struct MorkWalked *out)
{
    (void)core;
    (void)jump;
    (void)descend;
    sent.offers++;
    sent.action = action;
    sent.grabbing = grabbing;
    sent.forward = forward;
    sent.strafe = strafe;
    sent.yaw = yaw;
    sent.pitch = pitch;
    sent.hand = hand != nullptr;
    sent.build = build != nullptr;
    sent.built = build != nullptr ? *build : (MorkBuild){};
    sent.mode = mode != nullptr;
    *out = (MorkWalked){ .outcome = sent.outcome };
    if (sent.outcome == MorkWalkOutcome_Sent) {
        if (sent.calls < SENT_INPUTS_KEPT) {
            sent.actions[sent.calls] = action;
            sent.levels[sent.calls] = grabbing;
        }
        sent.calls++;
        sent.seq++;
        out->seq = sent.seq;
        out->tick = ++sent.tick;
    }
    return MorkResult_Ok;
}
