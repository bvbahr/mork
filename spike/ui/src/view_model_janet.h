#ifndef VIEW_MODEL_JANET_H
#define VIEW_MODEL_JANET_H

#include "intent.h"
#include "janet.h"
#include "view_model.h"

// The view model as a frozen Janet value, so a script cannot mutate what it is shown:
//     {:player "Ana" :items 30 :health 72 :health-max 100 :held 0 :selected 12
//      :containers {:hotbar {:layout :slots :columns 8 :open true :slots [item-or-nil ...]}
//                   :pockets {:layout :grid :width 6 :height 3 :open true :items [item ...]}
//                   :floor {:layout :pile :open true :stack item-or-nil} ...}}
// with each item {:id :kind :name :category :count :weight :condition :w :h}, plus
// :stack {:kind :limit :pile} when it stacks, :opens for a bag, and :x :y :rotated in a grid.
Janet view_model_janet(const ViewModel *vm);

// Reads an intent the client's model knows out of a script's value; false for anything else.
// It never allocates.
bool intent_read(Janet value, Intent *out);

#endif
