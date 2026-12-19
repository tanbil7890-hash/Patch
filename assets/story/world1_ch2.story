# Galactose Galore -- World 1, Chapter 2: The Caramel Mill.
# Entry: `ch2_start`. Exits into the existing `first_trade` (world1.story).
# Format: crates/audio_narrative/STORY_FORMAT.md

== ch2_start
@card
@music none
* Chapter 2
* The Caramel Mill
-> ch2_mill_morning

# ---------------------------------------------------------------------------
# Monday at the mill
# ---------------------------------------------------------------------------

== ch2_mill_morning
@music none
* The caramel mill leans against the refinery's east wall, like it got tired and sat down there forty years ago.
* Inside are six copper vats with a paddle in each, turning slow. The paddles hum as they go, low, all on the same note.
Pip [happy]: This is my vat. Number four. I named it Gerald.
Fizz [tired]: You can't name a vat.
Pip: I already did, so.
* Pip got moved off the sour line on Friday. The mill was short of hands. It's always short of hands.
* Fizz asked to be moved too. Nobody asked her why.
Ralsei [soft]: I asked if I could help stir. The man at the door said yes before I finished asking.
Ralsei [happy]: I'm good at stirring. I make soup. Well, I made soup. Before the sky.
* He has the bent ladle tucked in his belt. He keeps touching it, to see if it's still there.
Fizz: Don't use that in the vat. It'll come out a spoon.
Ralsei [worried]: Oh. No, I wasn't going to. I just like knowing where it is.
* The caramel goes gold, then brown. You're supposed to pull the gate lever when it hits brown. Not dark brown. Brown.
Pip: How do you know which brown?
Fizz: You smell it. When it smells like toast that's about to be a problem, you pull.
Pip [quiet]: That's not a real measurement.
Fizz: It's the only one there is.
(pause 1.0)
* A gumball cannon hangs on the wall over the door, bolted to a mount. A label on it says PEST CONTROL. Under that, smaller: ASK FIRST.
Pip: That's for the rats. Mr. Brittle says they're as big as a dog. I've never seen one.
Fizz [quiet]: Nobody's seen one. He just likes having it.
* The thermometer on vat four ticks up. Pip leans over the rim to watch it go.
-> ch2_burn

# ---------------------------------------------------------------------------
# The burn
# ---------------------------------------------------------------------------

== ch2_burn
Pip [happy]: There's a bubble in here as big as my head. It keeps almost popping. Gerald's doing it on purpose.
Fizz [worried]: Pip. Back.
Pip: I'm back, I'm totally --
* The bubble pops. A string of caramel jumps the rim and lands across the back of Pip's hand.
Pip [scared]: Ow. OW. Fizz, it's stuck, it's still hot, it won't --
(pause 0.6)
Fizz [angry]: Rinse trough. Go. Don't pick at it!
Ralsei [scared]: Oh no. Oh no, oh no. What do I... what should we do?
> Drag Pip to the rinse trough with Fizz. -> ch2_burn_trough
> Grab the first-aid tin off the wall. -> ch2_burn_tin
> Pull the gate lever on Gerald. Somebody has to. -> ch2_burn_lever

== ch2_burn_trough
* The water is cold and smells like pennies. Pip yells. Then she just breathes, very loud, through her nose.
Fizz [quiet]: Keep it under. Count with me. One. Two.
Pip [sad]: I can count, Fizz...
Fizz: Then count.
-> ch2_bandage

== ch2_burn_tin
* The tin is dented and the lid sticks. Inside there's one roll of gauze and about forty safety pins.
Ralsei [worried]: That's all? For a whole mill?
Fizz [angry]: Bring it here. And the water. I said the water, scarf.
-> ch2_bandage

== ch2_burn_lever
* You pull. The gate opens and the caramel slides out brown, just brown, into the trays.
* Nobody notices. Over at the trough Pip is crying, and Fizz is holding her hand under the tap with both of hers.
Ralsei [quiet]: ...That was the right brown, I think. Thank you.
-> ch2_bandage

== ch2_bandage
@music lullaby
Ralsei [worried]: Can I? I'm sorry. I'll be gentle. Sorry. I haven't started yet, I'm just saying sorry early.
Pip [sad]: It's okay.
Ralsei: Sorry. Up a little. Sorry, is that tight? It looks tight.
Pip: You said sorry seven times.
Ralsei [worried]: Did I? Sor-- oh.
* He wraps it twice. Then four more times, because stopping seems worse. Then he ties it off.
* It's a bow. A neat one, with even loops.
Pip [quiet]: ...It's a bow.
Ralsei [sad]: My hands only know the one knot. It's for shoes. I'm sorry. I can redo it.
Pip [happy]: No! Leave it. It looks like a present.
Fizz [tired]: It looks like a mitten.
Pip: A present mitten.
(pause 1.2)
* Fizz checks the gauze anyway, pressing at the edges with her thumb, very lightly. She doesn't say anything about the bow.
Fizz [quiet]: You're not lifting anything today.
Pip: I can stir with my other hand.
Fizz: You can sit on the crate with your other hand.
-> ch2_brittle

# ---------------------------------------------------------------------------
# Mr. Brittle
# ---------------------------------------------------------------------------

== ch2_brittle
@music none
* Mr. Brittle comes down the catwalk at half past ten, like he does every day, with a pencil behind one ear.
* He's pink. Not bright pink. The kind of pink that's been through the wash a lot.
* Something folded is tucked under the clip on his clipboard. Pink paper. The corner says APPR, and the rest is under his thumb.
Mr. Brittle [tired]: Vat two. Rosie. You've got your gloves off again, sweetheart. It spits. Gloves.
Kid [quiet]: Sorry, Mr. Brittle.
Mr. Brittle [soft]: Don't be sorry. Be gloved. Take five after, your arms look done.
* He walks on. Stops at vat four. Pip on the crate. The bow.
Mr. Brittle [angry]: What's this. Why's four standing still?
Pip [scared]: I got burned. Just a bit. I'm sitting on it. Not on it. Next to it.
Mr. Brittle: Who opened the tin?
Ralsei [worried]: Me. That was me. I'm sorry, I didn't know it was --
Mr. Brittle [tired]: That tin comes out of the mill budget. Mill budget comes out of the line. You see how that goes.
Mr. Brittle: And you. Lime. Paddle four isn't going to turn itself.
> Step between him and Pip's crate. -> ch2_brittle_step
> Just take the paddle and start stirring. -> ch2_brittle_stir
> Look at the pink paper on his clipboard. -> ch2_brittle_paper

== ch2_brittle_step
* You get up off the floor and stand in front of the crate. You're not tall. It's still a lot of standing.
Mr. Brittle [worried]: Easy. Easy, flyer. I'm not -- nobody's hitting anybody.
-> ch2_brittle_fizz

== ch2_brittle_stir
* You take the paddle. The handle is still warm from Pip. Gerald groans and starts turning.
Mr. Brittle: There. See. That's all I'm asking.
-> ch2_brittle_fizz

== ch2_brittle_paper
* He sees you looking. He shifts his thumb, and the whole word shows. APPROVED. There's a little printed heart next to it.
Mr. Brittle [quiet]: Came with the morning post. Everybody pink got one. Didn't ask for it.
-> ch2_brittle_fizz

== ch2_brittle_fizz
Fizz [angry]: You gave Rosie five minutes.
Mr. Brittle: What?
Fizz: Rosie's arms were tired. You gave her five minutes. Pip's got a burn and you gave her a bill.
Fizz: You call Rosie sweetheart. You call me Lime. I've worked here two years. It's Fizz.
(pause 1.8)
Mr. Brittle [quiet]: I don't...
* He looks down at the clipboard, like the answer is on it. The pink paper is still there, under the clip.
Mr. Brittle [quiet]: I've got a quota. They put the quota up twice since the moon.
Mr. Brittle: I've got a boy at home. He's six. He's pink. The paper says he's fine, and I...
(pause 1.4)
Mr. Brittle [tired]: I read it at breakfast. That's all I did. I just read it.
* Nobody says anything. Vat six hums. The four-minute bell rings next door at the refinery.
* Mr. Brittle tears a gold sticker off a sheet on the back of the clipboard. A star. He holds it out to Pip.
Mr. Brittle [soft]: For the... for being brave about it.
Pip [quiet]: Thanks.
Fizz [angry]: That doesn't count.
Mr. Brittle [tired]: No. I know. Take the rest of the day, kid. Paid. I'll find it somewhere.
* He goes back up the catwalk. Slower. At the top he takes the pink paper off the clipboard and puts it in his coat instead.
Pip: I'm keeping the sticker, though.
Fizz [quiet]: ...Yeah. Keep the sticker.
-> ch2_scout

# ---------------------------------------------------------------------------
# The scout
# ---------------------------------------------------------------------------

== ch2_scout
@music none
* Thursday. Late in the shift. The paddles are humming their one note when another note starts, right on top of it. Higher.
Ralsei [worried]: Do you hear that? That's not Gerald.
* It comes in through the vent over vat one. Shaped like a piping bag with the tip cut off, and an eye where the tip should be.
* It hangs in the air over the vats with no wings at all. A thin pink light comes out of the eye and touches the floor.
Pip [scared]: Fizz...
Fizz [quiet]: Don't move. Don't stop stirring. Just keep doing what you're doing.
Glaze Scout: Survey. Please continue working. Please continue being your color.
* The light goes down the row of vats. Kid by kid. It stays on each one for exactly the same time.
Glaze Scout: Pink. Approved. Pink. Approved. Pink.
* It stops on Pip. Her face goes blue in the light. Bluer.
Glaze Scout: Blue raspberry. Noted.
Glaze Scout: Lime. Noted. Lime. Noted.
* Fizz doesn't look up. Her knuckles have gone pale on the paddle.
* The light reaches Lemmy, who came over from the refinery at lunch and never went back.
Glaze Scout: Lemon. ...Pending.
Lemmy [quiet]: ...
* It reaches Ralsei and stops for longer than the others. Then it ticks twice.
Glaze Scout: Scarf. Not candy. Disregard.
Ralsei [quiet]: Oh. That's... I don't know how I feel about that.
* The light swings to you. It hangs there. It makes a small noise, like a question with no words in it.
Glaze Scout: Unregistered. Unregistered. Flying unit, please hold still to be sorted.
(pause 1.2)
* You don't hold still. It doesn't try again. It hums once, high, and goes back up through the vent.
* For a while the only sound is the paddles. Then Rosie at vat two starts crying, quietly, with her gloves on.
Mr. Brittle [scared]: Keep it turning. Everybody. Keep it turning, it'll burn if you stop.
* His voice is thin. He's standing in the middle of the floor, and he doesn't seem to know which way to face.
-> ch2_lemmy_drone

== ch2_lemmy_drone
@music lullaby
* After the whistle. Out by the trays, where the caramel cools in long flat sheets. It smells like toast that's about to be a problem.
* Lemmy has a caramel wrapper flat on one knee and a burnt match. The drone is already on it. The vent, the light.
Pip [quiet]: You got the eye.
Lemmy [quiet]: it has a seam. under the eye. did you see.
Pip: No. I was looking at Fizz.
* Lemmy draws the eye last. Closed, with a line across it.
Ralsei [soft]: Why closed?
(pause 1.6)
Lemmy [quiet]: so it can't see the rest of the drawing.
* The rest of the drawing is the mill. Every vat, and a kid at every vat, all in burnt-match black.
* Mr. Brittle is in it too, standing in the middle of the floor. Lemmy made him very small.
Fizz: You put him in.
Lemmy [quiet]: he was there.
Fizz [tired]: ...Yeah. He was.
Pip: Lemmy, what's pending mean?
* Lemmy keeps drawing. A long time. Then holds up the wrapper so Pip can see her own hand on it, with a bow.
Lemmy [quiet]: means i'm next. or i'm not.
Ralsei [worried]: You're not. I mean... you might not be. Sorry. I don't know that.
* Lemmy rolls the match between two fingers and says nothing. Then draws a second drone, way off in the corner, very small.
-> ch2_payday

== ch2_payday
@music none
* Friday. Pay comes in brown envelopes with the names typed on. Pip's says Pip.
* Fizz's says LIME. Someone has crossed it out in pencil and written Fizz.
Fizz [quiet]: ...Huh.
Pip: Mine's got an extra coin in it. Is that the burn coin?
Ralsei [soft]: I think that's the burn coin.
Fizz: Come on. Let's go see what the board says. It's always worse on Fridays.
* You walk around to the refinery gate. Pip holds her envelope with her good hand, out in front, like it might spill.
-> first_trade
