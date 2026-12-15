# Mixing r-engine's sound log

This page is for someone who writes a mixer that plays r-engine's sound log; [cli.md](cli.md#the-sound-log-eventsjson-sounds) describes the log's rows and fields. It gives the rules r-engine uses for volume, timing, position and pitch, so that your mixer and the log agree.

Each rule names its source. Where it says "r-engine's choice", Roblox's documentation doesn't cover the point, and we picked a simple rule that fits what the documentation does say. Roblox itself may sound different there.

Distances are in studs, times in seconds and speeds in studs per second. Gains are factors on the samples: 1 leaves them unchanged, 0 is silence.

## The gain of a voice

A voice is one Sound, or one copy of a Sound, while it plays. Its gain is:

```
Sound.Volume * group gain * attenuation
```

A Sound that isn't in a part or an attachment has no attenuation, so leave that factor out. The result goes into the panning formulas below.

When the gain changes, go to the new value in a straight line over 10 ms. A sudden jump makes a click. Miller Puckette's *The Theory and Technique of Electronic Music* (section 1.5) gives 0 to 30 ms as the range for such ramps, depending on the sound. 10 ms is r-engine's choice: it is over before the next row of a log recorded 60 times a second.

## Sound groups

The group gain is the Volume of the Sound's SoundGroup, times the Volume of every SoundGroup that one is nested in. A Sound without a group has a group gain of 1.

```
group gain = group.Volume * parent group.Volume * ...
```

A Sound at Volume 0.5 in a group at Volume 0.5 plays at 0.25, which is the example on Roblox's [SoundGroup page](https://create.roblox.com/docs/reference/engine/classes/SoundGroup).

- Only the Sound's `SoundGroup` property puts it in a group. Parenting a Sound under a SoundGroup does nothing (same page).
- Groups nest by being parented to each other ([Sound groups](https://create.roblox.com/docs/sound/groups)). They can be anywhere in the tree ([SoundService](https://create.roblox.com/docs/reference/engine/classes/SoundService)).
- Each group's Volume is held to 0 to 10, its documented range.
- r-engine's choice: the nesting ends at the first parent that isn't a SoundGroup. A Folder between two groups separates them.

## Copies

Two things play a copy of a Sound instead of the Sound itself: `SoundService:PlayLocalSound`, and removing a Sound whose `PlayOnRemove` is true. A copy is a voice of its own.

A copy stays in its Sound's group. Roblox's [SoundService page](https://create.roblox.com/docs/reference/engine/classes/SoundService) says that a local copy keeps the effects of the Sound's groups. It doesn't say what happens when a group's Volume changes while the copy plays. r-engine's choice is that the copy follows the group, as any sound in it does, and that a PlayOnRemove copy works the same way.

## When a change is heard

This covers Play, Resume, Pause, Stop, and writes to TimePosition, PlaybackRegion and LoopRegion.

- If the sound's asset has loaded, the change is heard at the moment of the call or the write.
- If the asset is still loading, nothing is heard until it has loaded. The changes then apply in the order they were made, and the playhead starts to move. A Sound that was played and then stopped while loading stays silent.

Roblox's [Sound page](https://create.roblox.com/docs/reference/engine/classes/Sound) says that a Sound is ready to play once it has loaded, and it describes the calls without naming a delay. The exact moment within a frame, and what happens to changes made while loading, are r-engine's choices.

## The listener

Placed sounds are heard from a listener, which has a position and a direction. `SoundService:SetListener` chooses it ([ListenerType](https://create.roblox.com/docs/reference/engine/enums/ListenerType)):

| Type | Position | Direction |
|---|---|---|
| Camera (the default) | the camera | the camera |
| CFrame | the given CFrame | the given CFrame |
| ObjectPosition | the object | the camera |
| ObjectCFrame | the object | the object |

If the listener is an object and there is none, placed sounds aren't heard. The documentation says this for a listener object set to nil ([SoundService](https://create.roblox.com/docs/reference/engine/classes/SoundService)). Treating an object that is gone in the same way is r-engine's choice. Sounds without a place still play.

The log says so in `listener`: an entry whose `cframe` is `null` means that there is no listener from its `time` on, until the next entry with a CFrame. There is one such entry when the listener goes, and none while it stays gone. If it is gone when the first placed voice starts, the list begins with it. The voices' own rows don't change, so give every placed voice a gain of 0 for that time.

```json
{"cframe": null, "time": 1.25}
```

## Attenuation

A placed sound gets quieter with distance. `min` and `max` are the Sound's `RollOffMinDistance` and `RollOffMaxDistance`, `s` is `SoundService.RolloffScale`, and `d` is the distance from the listener to the sound.

The gain is 0 when `d >= max`. Otherwise it is 1 when `d <= min`. Between the two, it depends on `RollOffMode`:

| Mode | Gain |
|---|---|
| Inverse | `min / (min + s * (d - min))` |
| Linear | `1 - s * (d - min) / (max - min)`, never below 0 |
| LinearSquare | the Linear gain, squared |
| InverseTapered | the smaller of Inverse and LinearSquare |

The modes are from Roblox's [RollOffMode page](https://create.roblox.com/docs/reference/engine/enums/RollOffMode) and the chart in [Sound objects](https://create.roblox.com/docs/sound/objects#rolloffmode). With `s = 1`, Inverse is the documented `min / d`. The documentation says that a higher RolloffScale makes the curve steeper but gives no formula. The place of `s` is taken from the inverse and linear distance models in the [OpenAL 1.1 Specification](https://www.openal.org/documentation/openal-1.1-specification.pdf), sections 3.4.2 and 3.4.4.

r-engine's choice: if `max` isn't above `min`, the sound has a gain of 1 up to `max` and is silent from there on.

These formulas treat a sound as a single point. They don't include the wider source that `SoundService.VolumetricAudio` gives a sound inside a part.

## Left and right

Take the direction from the listener to the sound, as a vector of length 1, and find how much of it points along the listener's right axis:

```
p     = dot(direction, listener right)     -1 is fully left, 1 is fully right
left  = gain * sqrt((1 - p) / 2)
right = gain * sqrt((1 + p) / 2)
```

A sound in the middle has a gain of 0.707 in each ear. A sound fully to one side has 1 in that ear and 0 in the other. The total power stays the same as the sound moves around the listener.

Roblox's documentation says that the listener influences the left/right balance, but not how. The formula is the equal-power panning of the [W3C Web Audio API](https://www.w3.org/TR/webaudio/), written with `p` instead of an angle. Three details are r-engine's choice:

- A sound straight above or below the listener is in the middle.
- A sound behind the listener is the same as one in front.
- A sound exactly at the listener is in the middle.

A placed stereo sound is mixed to mono first, `0.5 * (left channel + right channel)`, because it comes from one point. This is also r-engine's choice.

A sound without a place isn't panned. Stereo plays as it is, and mono plays in both ears at full gain. That makes a mono sound without a place 3 dB louder than the same sound placed straight ahead at close range.

An AudioEmitter heard by an AudioListener uses the same panning formula, with the emitter's audibility as the gain. Audibility already includes distance and angle ([AudioEmitter:GetAudibilityFor](https://create.roblox.com/docs/reference/engine/classes/AudioEmitter)), so don't attenuate it again.

## Pitch

A placed sound changes pitch when it and the listener move towards or away from each other. This Doppler effect is a factor on the Sound's playback speed.

First find the velocity of the sound and of the listener from their recorded positions. At a given time, it is the change in position between the sample before and the sample after, divided by the time between them. Outside the recorded samples it is 0.

```
c     = 343 * DistanceFactor                                   speed of sound, studs per second
l     = DopplerScale * (listener velocity along the line) / c
e     = DopplerScale * (sound velocity along the line) / c
pitch = (1 - l) / (1 - e)
```

"Along the line" is the part of the velocity that points from the sound to the listener. `l` and `e` are each held between -0.6 and 0.6.

DistanceFactor is the number of studs in a metre, 3.33 by default, and DopplerScale makes the effect stronger or weaker ([SoundService](https://create.roblox.com/docs/reference/engine/classes/SoundService)). The formula and the speed of sound, 343 m/s in air at 20 °C, are from OpenStax *University Physics Volume 1*, sections [17.7](https://openstax.org/books/university-physics-volume-1/pages/17-7-the-doppler-effect) and [17.2](https://openstax.org/books/university-physics-volume-1/pages/17-2-speed-of-sound). Taking the speeds along the line and multiplying both by the scale follows section 3.5.2 of the OpenAL 1.1 Specification.

The limit of 0.6 is r-engine's choice. The formula divides by 0 at the speed of sound, and an object that teleports would reach that for one row. With the limit, the pitch stays between 1/4 and 4.

The effect applies only to Sounds. Roblox's SoundService page says that DistanceFactor and DopplerScale don't affect AudioPlayer or AudioEmitter.
