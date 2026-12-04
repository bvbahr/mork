#ifndef VIEW_MODEL_JANET_H
#define VIEW_MODEL_JANET_H

#include "intent.h"
#include "janet.h"
#include "view_model.h"

// The view model as a frozen Janet value, so a script cannot mutate what it is shown:
//     {:player "Ana" :items 46 :health 72 :health-max 100 :held 0 :selected [:pockets 3]
//      :containers {:pockets {:columns 8 :open true :slots [item-or-nil ...]} ...}}
// with each item {:id :name :count :max-stack :weight :condition :category :opens?}.
Janet view_model_janet(const ViewModel *vm);

// Reads an intent the client's model knows out of a script's value; false for anything else.
// It never allocates.
bool intent_read(Janet value, Intent *out);

#endif
