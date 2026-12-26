# Design: the trial of the look's light

This is the design of a trial that is not merged. It draws the whole light with real values and answers two things: does it fit the budgets, and what does the owner say to the haze and the depth of the shade. What lands afterwards is thought out in CARRIED.md and gets a design and a review of its own, step by step.

*Measured* figures come from the unit named beside them, on the reference machine. All others are *reckoned*. This unit has measured nothing yet.

"The study" is task/look-study. The trial can switch between the study's values and the proposed ones below, since the owner compares them. All bounds here are for the proposed ones.

## Shade
**Where it goes.** The light at a place stays as it is: the level through the night's curve, times the light's hue. Shade is a separate share for each linear channel, in the place of today's face share. The albedo is known by then, with its cracks drawn on it, and not lit yet.

**In the open** it is a mix of a lower and an upper sky light by how far the face looks up, plus the sun's or moon's light by how far the face looks at it. **Without sky** it is content's fixed share for each of the six directions, and a normal between them gets the mix that slopes get today. **Between the two** it goes by how much of the sky's light reaches the place, before the hour is laid on it: nothing up to half of the most there can be, then in a straight line to the whole. A torch does not change that, so a lit room gets no sun.

**Terrain** picks a ready shade by the face's number, which it has. It needs no further value across the stage. **Slopes** keep the share from the vertex stage. **Actors** work the same out from their own normal, and lose their fixed sun, which shines in caves today.

**The floor.** Shade by facing keeps at least 0.75 to the power 2.2 on each linear channel, which is three quarters of the brightness on the screen. It holds with and without sky, for terrain, slopes and actors. It is a bound on facing alone: the darkening in corners comes on top, as today. Each light level reads as an equal step (D-POPK6KKQKG2YHS3Z). So moonlit ground at level 4 reads as 3 at its darkest, still over the 2 of a sheltered place. By day the darkest face reads as 11.2 of 15. A zombie would see about 9.5 m at that level and sees 12, so the picture misleads by about a fifth.

**The night's ceiling.** The lower and the upper sky light, each with the moon added, come to at most the full share on each channel. No face then looks better lit than a zombie finds it.

**What changes for the player,** as the share of brightness left on the screen:

| | Today | Proposed |
|---|---|---|
| Room lit by a torch, terrain: walls | .82 and .90 | the same |
| Room lit by a torch, terrain: underside | .73 | .75 |
| Room lit by a torch, actor: from above | 1.05 | 1 |
| Room lit by a torch, actor: sides, by where they look | .56 to .91 | .82 to .90 |
| Room lit by a torch, actor: underside | .46 | .75 |

An actor in a cave gets flatter and easier to see. In the study's warm day a wall away from the sun keeps .60 and an underside .53. Here they keep .75 or more.

## Sun and moon
The trial gives the sun a height at hours of the day, with straight lines between: 10° under the horizon at 5:00, 15° over it at 7:00, 50° at 12:30, 15° at 18:00, 10° under it at 20:30 and 50° under it at midnight. It goes round by 15° an hour, with the study's warm bearing of 162° at 12:30. The moon stands opposite. Each one's strength grows from nothing at the horizon to the whole at 5°, so there is one light at a time and no jump. The clock is today's (D-GYSU6IRHWRKW2AAF).

A look for high sun counts wholly from 35° up, one for low sun at 10° and the night's from 5° under the horizon down, with straight lines between. The hue of a mix is scaled back to full value, as today.

## Sky and haze
**One function** gives the colour in a direction. A low colour goes over into an upper one along a smooth step from the horizon to seven tenths of the way up, so it begins without a slope and leaves no line there, which the study's did. A glow is mixed in by the square of how far the direction turns to the sun, and fades with height. The haze is the same function at the horizon. The processor mixes day and night into one set of colours first. The study worked out both for each pixel.

**Clouds and stars** are the study's, without the clouds' third layer. Stars are only worked out while the night's look counts. **Holes:** the study's hazed hills cut holes in the clouds. Here, over the last stretch before the view's edge, a hill above the clouds' lower limit takes the clouds too.

**What haze may do** (D-UHPLHWSKSBGO7K5L) stays, and only the colour changes. It is as bright as the sky's light at the place, and becomes the full sky only over the last stretch and where sky reaches. So a lit tunnel does not turn pale and the dark stays black.

**How much of a surface is left** is the fog's share times the air's. The fog goes in a straight line from its beginning to the view's edge at 128 m. For the air, take the distance beyond its beginning, and nothing before it; divide by the thickness; raise to the power. The share is the exponential of minus that.

| Metres | 4.8 | 12 | 24 | 48 | 64 | 80 | 96 | 112 |
|---|---|---|---|---|---|---|---|---|
| Today, fog from 80 m | 1 | 1 | 1 | 1 | 1 | 1 | .67 | .33 |
| Study, warm, fog from 80 m | 1 | .98 | .91 | .76 | .67 | .58 | .33 | .14 |
| Study, cold, fog from 80 m | .99 | .93 | .80 | .58 | .46 | .36 | .18 | .07 |
| Proposed, warm, fog from 96 m | 1 | .99 | .96 | .89 | .84 | .79 | .75 | .35 |
| Proposed, halfway, fog from 96 m | 1 | .98 | .94 | .85 | .79 | .73 | .68 | .31 |
| Proposed, cold, fog from 96 m | 1 | .97 | .91 | .80 | .72 | .65 | .59 | .26 |

These hold by day and by night. They hold in the measured and the shipped view alike, because the trial begins the fog at three quarters of the view in both. A zombie is about 10 pixels tall at 96 m, and what is left there cuts both ways. In slice/hordes' design a new zombie turns up from one frame to the next just past 96 m, and the fog softens that. More haze hides it better, and hides a horde that is there from a player who looks for one.

## Tone curve
It is arithmetic in the draw that scales the world to the window. The HUD is drawn after it and does not change. The mark on the aimed block does. Contrast works on a pixel's brightness, and the colour is scaled with it; saturation and tint come after.

It changes nothing up to the brightness of a white surface at the night's level, which follows from that level and the light curve's exponent and is 0.267 at today's values. It is at its full strength 0.18 above that. It may take at most a twentieth of a pixel's brightness, whatever its colour. The study's darkened corners are left out. The trial's shots go through the curve before they are saved, or the owner would judge a picture that no player sees.

## The proposed values
Colours of light are linear, red, green, blue. F is the floor, 0.75 to the power 2.2, and is never written rounded. The study's sky lights are scaled up whole until their lowest channel is F, so their tint stays. Halfway is the mean of the other two throughout, thickness and power of the haze excepted.

| | Warm | Cold |
|---|---|---|
| Upper sky light, day | F, .684, .951 | .763, .812, .870 |
| Lower sky light, day | F, .539, .574 | F, .583, .656 |
| Sun, high | .950, .652, .402 | .590, .646, .697 |
| Sun, low | .950, .500, .220 | .590, .580, .560 |
| Sky by day: low, upper, glow | b2aa9a, 6d8598, e8c896 | 9fa7ad, 858f98, c4cacd |
| Glow's strength, high and low sun | .75, .90 | .35, .50 |
| Clouds: light, dark, amount, lower limit | e6d2ae, 8b9092, .60, .12 | b4bbc0, 79838c, .80, .10 |
| Upper sky light, night | .65 on each | .75 on each |
| Moon | .35 on each | .25 on each |
| Air: beginning, thickness, power | 6 m, 240 m, 1.25 | 4 m, 160 m, 1.15 |
| Saturation, tint | .80, fffaf2 | .72, f4faff |

Halfway's air has 5 m, 200 m and 1.2. For all states: the lower sky light at night is F on each channel, the light's hue is today's by day and by night, contrast is .40, and the tint is scaled by 1.02. The night's low sky is today's 0a0d12, its upper one the study's. The study's night horizon is about as bright as moonlit ground, and a zombie in front of it would be lost.

Sun, low, is new: the study has no picture of a low or a very high sun.

## Scenes and limits
From D-CBCY4M2MH23FPM7A, GPU p99. Terrain and sky get one span around both, with a timer for each beside it.

| Scene (run) | Terrain and sky 7 ms | Actors 4 ms | UI and post 1 ms | Whole frame 14 ms |
|---|---|---|---|---|
| Standing (`frame`) | held | held | held | held |
| Standing, window of 1080 lines | reported | reported | held | held |
| Walking (`frame-walk`) | held | held | held | held |
| Mostly sky (the trial adds it) | held | | held | held |
| Wall of cracks (`frame-cracks-wall`) | held | | held | held |
| Cracks far apart (`frame-cracks-scattered`) | held | | held | held |
| Carried light at night (`frame-beam-night`) | held | held | held | held |
| Crowd by day (`crowd-d256`) | held | held | held | held |
| Crowd by night (`crowd-d256-night`) | held | held | held | held |
| Crowd by night, near and lit (`crowd-d256-night-near-lit`) | held | held | held | held |
| Shipped view, standing and with the crowd by night | reported | reported | reported | reported |

The window of 1080 lines is held because the UI is drawn at the screen's own resolution, and the curve is paid by those pixels too.

**When a limit is kept.** Five valid visits of the new build, in turn with the old one's. A limit is kept if every visit is within it, else it is broken. If the old build breaks the same limit in the same round, that goes to the owner with both figures. What a part costs is reported as the median difference of the pairs with its range, and decides nothing.

**Cracks and this light are in one shader and add up.** Of terrain's 7 ms the wall of cracks takes 3.7 and the cracks far apart 4.3 (*measured*, one to three runs each, slice/bashing). The standing scene takes 4.6 without a crack (*measured*). So the light has about 2.4 ms in the dearest of them, and the cracks are no longer what decides. The build with cracks also holds a texture of 3 MB, on one of the fragment stage's texture units.

**The near, lit crowd is the tightest frame.** On ground of 0.5 m steps, and with the one saving the horde keeps, it takes 4.71 to 4.74 ms of the actors' 4 with their upload counted, terrain 6.52 to 6.59 of 7, and 12.4 to 12.5 of the frame's 14 (*measured*, five runs, task/rough-crowd). Until now most of that scene's crowd hung over a valley without a floor, so its older figures (about 3.6) flatter and are not to be planned with. So three limits bind there, and the frame's is the loosest:
- Terrain and sky have about 0.4 ms left of their 7. This is the least room the light has in any held scene, where the cracks leave 2.4.
- The actors are over their 4 before any of this light is in them. What the light adds to an actor's pixel comes on top, so on actors the shade and the haze's colour are worked out for each corner of the mesh, not for each pixel, unless the trial shows that the pixel's cost is nothing.
- The whole frame has 1.5 ms left.

**The actors' limit stays 4 ms, and the beam's shadows on zombies get rougher for it** (the owner, 2026-12-24, asked by the horde). The horde brings the scene under 4 ms by testing the beam against walls once for each limb of a zombie (the owner, 2026-12-25). In its trial the actors then took 3.37 to 3.40 ms with one lamp and 3.82 to 3.92 with eight (*measured*, p99, task/rough-crowd), with the old zombie's bones. What that leaves, about 0.6 and 0.1 ms, is all that this light and the new zombie's mesh may add on actors in that scene, so the light's share there is cut before anything of the crowd's. The share of the beam that reaches a zombie comes as a number of its own, and the shade by facing is laid on it like on any other light. The scene stands on stepped ground, so the old build of a pair must stand there too: the trial starts from a main that has both the stepped scene and the rougher shadows.

**The shipped view** takes 6.72 ms for terrain already (*measured*) and will go over 7. What a player there loses is room for cracks, a crowd and lights at once. They can choose a nearer view.

## Night
**Played.** The owner plays the same night on the pinned build and on the trial's: same set, same hour, zombies at the same places. The distances are 4.8 m (a zombie sees them from there by moonlight), 12 m (from there in full light), 24, 48 and 96 m (where a horde should first be noticed). They say whether they find them in time, without a light and with one.

**Measured,** for each state, by day and by night, at eight places for each distance:
- The mask is the pixels each zombie covers. It is taken once, from the pinned build at noon with the fog's beginning moved to the view's edge, and used for both builds. A place whose mask is empty is replaced before any figure is taken.
- Each scene is shot with and without its zombies. The contrast is the mean, over the whole mask, of the absolute difference in brightness on the screen. A pixel without a difference counts as nothing.
- Each distance is compared with its own on the pinned build, by the median of the eight places.
- It must be at least the pinned build's times the state's share in the haze's table, divided by today's share there. What is lost is then the haze the owner is shown, and nothing beside it.

A state that misses the bound is shown to the owner with its figures.

## What can be cut
In this order, where something is too dear: clouds in the haze of far hills, with the clouds' lower limit raised instead; the clouds' second layer; saturation and tint; the glow in the haze. Clouds as a whole or the curve go only on the owner's word. If sun, shade and haze do not fit, the unit goes back to the owner.

## For the owner
All but the third are asked with the trial's pictures and a build they can play.
1. **Haze against seeing a horde.** *Recommended:* the thinner haze, with the fog beginning at three quarters of the view. The cold state still hides more at 96 m than today. They also see zombies turn up just past 96 m in each state, since thin haze shows that more plainly.
2. **How deep shade may be.** *Recommended:* it takes at most a quarter of the brightness, with and without sky. The warm state loses some contrast, and zombies in caves get flatter and easier to see, as the table shows.
3. **No darkened corners of the picture.** They hide a thing by where it is on the screen. *Recommended:* leave them out.
4. **The shipped view goes over terrain's 7 ms.** *Recommended:* accept it if its whole frame, measured with the crowd by night, stays within 14 ms.
