# Galactose Galore -- World 1, Chapter 3: After the Raid.
# Entry: `ch3_start` (card, then the existing `glaze_night_raid`).
# `glaze_night_raid` leads through `ch3_raid_sky` into `ch3_infirmary`; this chapter exits into `old_tart_story`.
# Format: crates/audio_narrative/STORY_FORMAT.md

== ch3_start
@card
* Chapter 3
* After the Raid
-> glaze_night_raid

# ---------------------------------------------------------------------------
# The infirmary
# ---------------------------------------------------------------------------

== ch3_infirmary
@music lullaby
* First light. The refinery's infirmary used to be the wrapper storeroom. The shelf labels still say FOIL, WAX, SEASONAL.
* The cots are wrapper bales with sheets thrown over them. Everything crinkles when you sit down.
Ralsei [tired]: Thirty-one. Thirty-two. Thirty...
(pause 0.8)
Ralsei [worried]: Hm. Did I already count that one? It's rolled up. They all look the same rolled up.
* He has every bandage in the refinery lined up on a SEASONAL shelf. He starts over from one.
* On the bale by the door sits the pink kid from line six. The one who stood in front of Pip's bunk.
* There's a frosting burn down her forearm. It's shiny, and if you lean close it hums. She keeps not scratching it.
Pip [quiet]: Hi.
Taffy: Hi.
Pip: I'm Pip.
Taffy: I know. You're on the bunk under the leak.
Pip: Oh. Yeah. It drips on me on Tuesdays. I don't know why only Tuesdays.
Taffy: It's when they run the steam pipe on the roof.
Pip [happy]: Really? I always thought it was a Tuesday thing.
* The bow is still on Pip's hand from the mill. Grey now. One loop flattened.
Taffy: What happened to your hand?
Pip: Caramel. What happened to your arm?
(pause 1.2)
Taffy [quiet]: Frosting.
Pip: Does it hurt?
Taffy: It's itchy. It hums. Like it's still deciding something.
Pip: Mine just hurts. Mine's boring.
Taffy: Yours has a bow, though.
Pip: Ralsei did it. It's the only knot he knows.
Ralsei [worried]: Sorry. Thirty-three. Sorry.
-> ch3_why

== ch3_why
Pip: Taffy. Why'd you do it? Stand in front.
Taffy: I was up anyway.
Pip: But you were dry. All of line six was dry.
Taffy [quiet]: I said I was up.
(pause 1.4)
Pip: Okay.
* Pip doesn't ask again. She sits down on the next bale over, which crinkles. They both pretend that's funny for longer than it is.
Taffy: You snore, you know.
Pip [angry]: I do NOT.
Taffy: Little ones. Like a kettle that's not sure.
Pip [laughing]: That's Fizz! Fizz is the kettle. Fizz sleeps right next to me.
Fizz [angry]: Fizz is standing right here.
-> ch3_fizz

# ---------------------------------------------------------------------------
# Fizz
# ---------------------------------------------------------------------------

== ch3_fizz
* Fizz has been in the doorway for a while. She has a tin cup of water in each hand and hasn't put either down.
Fizz: Line six.
Taffy: Yeah.
Fizz: Your poster says thank you. With a little heart.
Taffy [angry]: I didn't make the poster.
Fizz: Didn't take it down, either.
Taffy: Did you take yours down?
(pause 1.0)
Fizz [quiet]: ...Lemmy took mine down.
Fizz: So what do you want? Nobody pink comes down to the blue rows for nothing.
Taffy: Toast.
Fizz: What?
Taffy [tired]: Right now I want toast. That's what I want. You asked.
Ralsei [worried]: Fizz... thirty-four. She's hurt. Can it wait until she's less hurt?
Fizz [angry]: Everybody's hurt.
* Ralsei looks at you. He's holding a bandage in each hand and has, again, lost count.
Ralsei [quiet]: Could you...? I'm no good at this part.
> Count the bandages so Ralsei can sit down. -> ch3_choice_count
> Sit on the bale next to Taffy. Say nothing. -> ch3_choice_sit
> Ask Fizz to look at Taffy's arm. Properly. -> ch3_choice_arm

== ch3_choice_count
* You count. There are forty-four. Ralsei had gotten up to thirty-four three separate times.
Ralsei [soft]: Forty-four. That's more than I thought. That's good. That's... enough for what, I wonder.
* He sits on the floor with his back against WAX and shuts his eyes for a second. Only a second.
-> ch3_fizz_arm

== ch3_choice_sit
* You sit down by Taffy. The bale crinkles. Taffy glances at you and goes back to her arm.
Taffy [quiet]: You flew back in. For Old Tart.
* She doesn't say anything else. She doesn't move away, either.
-> ch3_fizz_arm

== ch3_choice_arm
Fizz [angry]: Why me?
Ralsei [soft]: Because you got Pip's caramel off in about two seconds. I'd still be saying sorry to it.
Fizz [tired]: ...Fine.
-> ch3_fizz_arm

== ch3_fizz_arm
* Fizz sets the cups down on FOIL and crouches and turns Taffy's arm to the window. She isn't gentle about it, and Taffy doesn't flinch.
* The burn runs from the wrist to the elbow. On the outside of the arm. The side you'd hold up if something was coming down at a bunk.
(pause 1.8)
Fizz [quiet]: You held it up. Over her.
Taffy: I didn't think about it. It was dark.
Fizz: That's worse. That means you'd do it again.
* Fizz digs in her pocket. A cracker, broken in two. One of Ralsei's. She holds out half without looking at Taffy.
Fizz: Not toast.
Taffy: ...It's fine.
Fizz [angry]: Doesn't mean anything.
Taffy: Okay.
* Taffy eats the cracker very slowly, like she's making it last. Fizz picks her cups back up and gives one to Taffy too.
-> ch3_ridge_news

# ---------------------------------------------------------------------------
# The ridge
# ---------------------------------------------------------------------------

== ch3_ridge_news
@music none
* Lemmy comes in without knocking, which is the only way Lemmy comes into anything. There's frosting dust in Lemmy's hair.
* A wrapper, held out flat. Licorice Ridge, from the gumdrop side. The two gingerbread houses at the top. Something new on each roof.
Ralsei [worried]: Lemmy, were you up on the ridge? Alone? Last night?
Lemmy [quiet]: this morning. it was quiet. it's not quiet now.
* On each roof, a pink tower. Thin and tall like a piping nozzle stood on end. Lemmy has drawn a light at the top of each.
Kid [scared]: That's the Hallorans' house. And the one with the porch swing. The Glaze took them. In the night, after here.
Kid: They're calling them sorting stations. I heard the speaker. It goes on and off all morning.
Fizz [quiet]: Sorting what?
(pause 1.6)
Kid [quiet]: Kids. Not ours, ours are all here. The farm kids from the east road. The Glaze rounded them up in the night.
Kid: Pink ones go out the front door with a ribbon. Blue and green go in the back, to a pen out by the woodpile.
* Ralsei reaches into his scarf without thinking. The folded socks from the cottage by the road are still in there.
Ralsei [quiet]: The east road. The house with the socks on the line. That was the east road.
Pip [scared]: Were they caught? Ralsei, were the socks people caught?
Ralsei [sad]: I don't know. I don't know, Pip. I'm sorry.
* Lemmy points to the tower on the left, then the one on the right. Then taps the little pen Lemmy drew behind each house.
Lemmy [quiet]: two. there's only two.
Fizz: Only.
* Lemmy shrugs and holds up two fingers, black with match soot.
-> ch3_plan

== ch3_plan
@music flight
Fizz [determined]: Gingerbread's weakest at the corners. Hit a corner, the whole wall goes. Everybody on the line knows that.
Taffy: The tower's frosting. It's stuck on top. You knock the house, the tower comes down with it.
Fizz: How do you know?
Taffy [quiet]: My uncle built the one with the porch swing. He used to complain about the corners.
* Fizz looks at her for a second. Then nods. Just once.
Fizz: Okay. We go round the back and get the pen open first. Then the flyer knocks both towers down. Both.
Pip: And Taffy shows us which corner.
Taffy: I'll draw it. Lemmy, can I have a wrapper?
* Lemmy hands one over without a word. That is, Pip whispers to you, a very big deal.
Ralsei [worried]: The laser. You'd have to use the laser again. On houses. Somebody's uncle's house.
(pause 1.2)
Ralsei [quiet]: It's forty-four bandages. I counted three times. I think I was stalling.
Ralsei [determined]: But there are kids up there. So... two towers. Before the next sorting. Before dark, maybe?
Taffy: The speaker says the next sorting is at sundown. It says it really politely.
Fizz [angry]: Course it does.
-> ch3_go

== ch3_go
@music lullaby
* Ralsei puts all forty-four bandages in a crate, very neatly, and tucks the crate under his arm.
Ralsei [soft]: Before we go. Someone should check on Old Tart. She was up all night sorting crystals in the dark.
Fizz [tired]: She's fine. She's always fine. She's sitting on the crate out back with that thermos.
Ralsei: I'm bringing her a bandage anyway.
Fizz: She's not hurt.
Ralsei [quiet]: I know. It's a small one.
* Taffy looks at the bow on Pip's hand, then at her own arm.
Taffy: Can you do mine like that? With the bow?
Ralsei [worried]: Oh -- it's not on purpose, it's just the only --
Taffy: I know. I want the bow.
* He does it. Forty-three left. She holds her arm up to the window and turns it so the loops catch the light.
-> old_tart_story
