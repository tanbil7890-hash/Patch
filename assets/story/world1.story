# Galactose Galore -- World 1: Gumdrop Flats and the Sour Patch line.
# The full game starts at `prologue`. Every scene below is reachable from it.
# Format: crates/audio_narrative/STORY_FORMAT.md

# ---------------------------------------------------------------------------
# Prologue: the first Glaze fall
# ---------------------------------------------------------------------------

== prologue
@music none
* The first Glaze fell at four in the morning, like warm pink snow. Everything it touched went quiet and shiny.
(pause 1.2)
Ralsei [scared]: Hello? Is someone under there? Oh -- oh, there's a hand. Hold on!
* Somebody digs you out of a drift of frosting with a soup ladle.
Ralsei [worried]: Are you all right? Don't sit up too fast. You were in that stuff a while.
Ralsei [soft]: I'm Ralsei. Sorry, I should've said that before I started digging. It felt rude to stop.
Ralsei [worried]: The sky's been doing this since the night shift let out. Pink, and then... heavy.
(pause 0.8)
Ralsei: The frosting hums when it lands. Did you hear it? I keep hoping that's just my ears.
Ralsei [quiet]: Everyone on Wafer Street ran for the cellars. I went the wrong way. Then I found you, so... maybe not wrong.
* Above the rooftops, something round and pale sits where the morning should be.
Ralsei [scared]: Please don't look at it too long. It looks back. I'm almost sure.
Ralsei [worried]: Um. What should we do first?
> Ask him what that thing in the sky is -> prologue_sky
> Look at the ladle. It's bent nearly in half. -> prologue_ladle
> Tell him you're fine. (You are not fine.) -> prologue_fine

== prologue_sky
Ralsei [quiet]: The grown-ups call it the Sugar Moon. It wasn't there last week.
Ralsei [worried]: The frosting comes off it. And the things that come down with the frosting... we've been calling them Glazers.
Ralsei [quiet]: They drifted right past the pink houses on Wafer Street. Only stopped at the blue ones. I don't understand why.
(pause 1.0)
Ralsei [soft]: Sorry. That's a lot to wake up to.
-> prologue_rejoin

== prologue_ladle
Ralsei [laughing]: Oh! Yes, it's -- it's quite bent. I've been digging for an hour.
Ralsei [soft]: It was my grandmother's. She used to say a ladle that's never bent never made any soup.
(pause 0.6)
Ralsei [worried]: I don't think she meant frosting. But I'm counting it.
-> prologue_rejoin

== prologue_fine
Ralsei [worried]: You're shaking a little, though.
(pause 0.8)
Ralsei [soft]: Me neither. Fine, I mean. I'm not. We can be not-fine and still walk, I think. Here, lean on me.
-> prologue_rejoin

== prologue_rejoin
* Something cracks, far off. A gingerbread chimney, tipping over slow, like it's thinking about it.
Ralsei [determined]: There's a place south of here. Gumdrop Flats. The refinery's there, and the refinery has a roof that holds.
Ralsei [worried]: Can you fly? You -- oh. You can fly. You just did, a little, by accident. Okay. Okay! That helps.
Ralsei [soft]: Stay close to me. I mean... I'll stay close to you. You're the one flying.
-> gumdrop_flats

# ---------------------------------------------------------------------------
# Gumdrop Flats
# ---------------------------------------------------------------------------

== gumdrop_flats
@music flight
* Gumdrop Flats. Low hills, green and red, sticky in the heat. Smokestacks on the far edge.
Ralsei [happy]: Oh, the gumdrops are still standing! I was so worried.
Ralsei [soft]: When I was little I thought they were sleeping animals. I used to tiptoe past.
(pause 0.6)
Ralsei [worried]: There's a frosting line down the middle of the east field, though. Like somebody drew it with a knife.
* Past the line, every green gumdrop has a pink X frosted on its side. The red ones are left alone.
Ralsei [quiet]: Just the green ones. They're the same gumdrop. Same sugar. I've eaten both. Sorry. Years ago.
* A gingerbread cottage sits alone by the road. The door's open. Socks still pinned on the clothesline.
Ralsei [quiet]: ...They left in a hurry.
Ralsei: Should we take the socks? To give back? It isn't stealing if we give them back. I think.
* You take the socks. Ralsei folds them very carefully and tucks them in his scarf.
Ralsei [determined]: The refinery's just past the ridge. Listen. You can hear the line from here.
* A low clank, then a hiss, then a clank. Like a big tired heart.
-> refinery_line

# ---------------------------------------------------------------------------
# The Sour Patch line
# ---------------------------------------------------------------------------

== refinery_line
@music none
* Big Sugar Refinery No. 2. Steam. A smell like burnt caramel. A bell that rings every four minutes, and nobody remembers why.
* Small green, red and blue shapes move along the conveyor, sorting crystals by hand.
Fizz [angry]: Hey. Hey! You can't land on the roof. It's a roof, not a pigeon.
Ralsei [scared]: Oh! Sorry! Sorry. Someone told us the roof holds?
Fizz: It holds. That's why we don't want you on it.
Pip [happy]: Fizz, they flew! They FLEW. Did you see the scarf one? He flew sideways.
Ralsei [laughing]: I was mostly holding on.
Pip: I'm Pip. That's Fizz. She's my cousin, kind of. Not really. She just acts like one.
Fizz [tired]: Pip. Line.
Pip: The line's fine, the line's always fine. Are you here to fix the sky?
(pause 1.2)
Ralsei [soft]: We're here to... um. We're trying.
Fizz [quiet]: Everybody's trying. Foreman says the sky's good for business.
Pip: The Glaze only hit the blue bunks last night. And Fizz's row. Fizz is lime.
Fizz [angry]: Pip. You don't have to tell everybody what color I am. They have eyes.
* The four-minute bell rings. Nobody looks up.
Fizz: Break's at the whistle. You can sit with us if you don't eat our stuff.
Ralsei [happy]: I brought my own! Mostly crackers.
Fizz [laughing]: Crackers. Okay. Okay, you can stay.
-> lemmy_wrappers

== lemmy_wrappers
@music lullaby
* Break. Out back, by the drums of spent syrup. A yellow kid sits apart, drawing on a flattened wrapper with a burnt match.
Pip [quiet]: That's Lemmy. Lemmy doesn't talk much. Lemmy draws.
Ralsei [soft]: Hello, Lemmy. Is it all right if I look?
(pause 1.4)
* Lemmy turns the wrapper around without a word. It's the refinery. Every window, every pipe. And a moon, drawn very small.
Ralsei [quiet]: Oh... you got the bell tower. Even the crooked bit.
Lemmy [quiet]: ...it's not crooked. it leans.
Ralsei [laughing]: Sorry. It leans.
* There's a stack of wrappers under Lemmy's knee. Pip slides one out before anyone can stop her.
Pip: This one's Old Tart. See? That's her hat.
* An older kid on the line, back bent. Only the outline. No color at all.
Ralsei [soft]: Why no color?
(pause 1.8)
Lemmy [quiet]: she's going pale. didn't want to guess wrong.
Fizz [angry]: Pip, give it back.
Pip [sad]: I was just showing...
* Lemmy smooths the wrapper flat on one knee and puts it away. After a while, Lemmy holds a clean one out to Ralsei.
Lemmy [quiet]: you can have one. draw something.
Ralsei [worried]: Oh! I'm not very good. I'll draw... a gumdrop. Everyone can draw a gumdrop.
* It looks like a potato. Lemmy keeps it anyway.
-> ch2_start

# ---------------------------------------------------------------------------
# The Candy Stock Market
# ---------------------------------------------------------------------------

== first_trade
@music crash
* The Candy Stock Market board hangs over the refinery gate. Little flip-letters, clicking all day long.
* GINGERBREAD FUTURES. LICORICE BONDS. TAFFY. And SOUR LINE LABOR, a ticker nobody on the line is allowed to buy.
Fizz [tired]: That's where the money goes. Up there. We just watch it go.
Ralsei [worried]: Gingerbread's up. Way up. Because the houses are falling, and... there are fewer of them.
(pause 1.0)
Ralsei [quiet]: So if we bought some now, we'd be making money off the Glaze. Off the houses.
Pip: Is that bad? It sounds bad. Is it still bad if you're also fixing the sky?
Ralsei [worried]: I don't know. I really don't. You decide. I'll hold the wallet. It's my wallet. But you decide.
> Buy Gingerbread Futures. Money is money. -> trade_gingerbread
> Buy Licorice Bonds. Slow, boring, nobody gets hurt. -> trade_licorice
> Don't buy anything. Not today. -> trade_none

== trade_gingerbread
* The letters flip. On paper, you now own three crates of somebody's houses.
Ralsei [quiet]: Okay.
(pause 1.2)
Ralsei [soft]: We'll use it for something good. We have to. I'm writing it down so we remember.
Fizz: He's actually writing it down.
-> glaze_posters

== trade_licorice
* Licorice Bonds, up a quarter. Nobody cheers.
Ralsei [happy]: Oh, that's nice. It's like planting a carrot.
Fizz [laughing]: Licorice. Of all things. You two are the worst investors I've ever met.
Pip: I like licorice.
-> glaze_posters

== trade_none
Ralsei [soft]: Okay. Thank you. I -- thank you.
Pip: You can just not? I didn't know you could just not.
Fizz [quiet]: You can't, if it's your wages up there. Guess you can if it isn't.
* Ralsei puts the wallet away. He doesn't look relieved, exactly. Just quieter.
-> glaze_posters

# ---------------------------------------------------------------------------
# The posters, and the licorice laser
# ---------------------------------------------------------------------------

== glaze_posters
@music none
* Next morning the posters are up. Every gate, every girder, pink ink still tacky.
* A Glaze swatch chart. PINK: APPROVED. PALE PINK: VERY APPROVED. RED: UNDER REVIEW. BLUE AND GREEN: IMPURE. PLEASE SORT YOURSELVES.
Pip [quiet]: Fizz. It's got my color on it.
Fizz [angry]: Got mine too. They spelled lime with a y.
Kid [quiet]: Mine's different. The pink kids' posters just say THANK YOU. With a little heart.
Ralsei [quiet]: Someone sat down and made a chart. Of colors. And then they printed a lot of them.
Old Tart [tired]: Sorted crystals my whole life. You sort by size.
(pause 1.4)
Pip: Lemmy, you're not on it. Yellow's not anywhere.
Lemmy [quiet]: ...means they haven't decided yet.
* Lemmy peels one off the gate, turns it over, and draws on the back. Pip and Fizz, side by side, the right blue and the right green.
-> licorice_laser

== licorice_laser
* Ralsei comes back from the tool shed holding something long and black and glossy, at arm's length, like it might bite.
Ralsei [worried]: The foreman keeps this behind the brooms. It's a licorice laser. I asked first. Well. I took it, and then I asked.
Ralsei [scared]: It fires on the beat. It hums, like they do. I don't -- I don't love that it does that.
Ralsei [soft]: You should hold it. Not me. My hands are shaking, and you fly straighter than I could ever aim.
> Take the licorice laser. -> laser_take
> Ask him if he's sure. -> laser_sure

== laser_take
* It's warm. Heavier than it looks. It smells like the corner store.
Ralsei [quiet]: Thank you. I'll carry the jawbreaker grenades. Those I can throw. Badly, but far.
-> ch3_start

== laser_sure
Ralsei [quiet]: No. But that poster says Pip and Fizz go first. So I'm sure enough.
* He puts it in your hands, then wipes his palms on his scarf for a long time.
-> ch3_start

# ---------------------------------------------------------------------------
# The night raid
# ---------------------------------------------------------------------------

== glaze_night_raid
@music battle
* That night. The four-minute bell rings at two minutes. Then again. Then it doesn't stop.
Fizz [scared]: Pip -- PIP, under the belt, now!
Ralsei [scared]: It's coming down sideways! It's never come down sideways!
Glazer [angry]: ...hmmmmm. hmmmmmmmm.
Ralsei [worried]: They're humming in time. Like a song. You can hear the one and the three.
Glaze Herald [proud]: Impure colors, remain in your bunks. Approved pinks, please continue sleeping. Thank you.
* The frosting comes down on the blue and green rows. Only those. The pink bunks stay dry.
Ralsei [determined]: So we go on the beat. Every time they hum, you fire. Ready? Oh, I'm not ready. Go anyway!
* The licorice laser kicks on the one and the three. The frosting splits, warm and buzzing. Glazers drip out like jelly off a spoon.
* A pink kid from line six climbs down from her dry bunk and stands in front of Pip's, arms out.
Glaze Sorter: ...Error. Approved pink is blocking impure blue. Please advise.
Fizz [angry]: Advise THIS.
* Fizz has the gumball cannon off the wall mount. It goes off on the downbeat. The Sorter goes off with it.
Kid [determined]: Pink row's up! Pass the jawbreakers down!
Pip [scared]: Old Tart's still on the line! She didn't hear the bell!
Fizz [angry]: She never hears the bell, she sleeps through it on purpose --
* You go back in. Ralsei goes with you, because of course he does.
* Old Tart is at her station in the dark, sorting crystals by feel, like nothing is happening.
Old Tart [tired]: Oh. Company.
Ralsei [scared]: Please come with us! Now! There's -- the roof --
Old Tart: Roof's held thirty years. It'll hold one more night. Pass me that scoop, would you.
Glaze Sorter: Unit is... beige? Beige is not on the chart. Skipping.
Old Tart [tired]: Beige. All that work, and I'm beige.
* The roof holds. Just barely. Outside, the bell falls silent.
-> ch3_raid_sky

== ch3_raid_sky
* One last Glaze bomb falls into the river.
(pause 1.4)
* Caramel climbs both banks. It reaches the doorsteps, the mill, then the hills beyond.
(pause 3.8)
* By daylight, every row is glazed. Even the approved ones. Nobody is missing.
Ralsei [tired]: We did it. I think we did it. My ears are still ringing on the one and the three.
-> ch3_infirmary

# ---------------------------------------------------------------------------
# Old Tart
# ---------------------------------------------------------------------------

== old_tart_story
@music lullaby
* Morning. The line is shut for cleanup. Old Tart sits on an upturned crate with a dented thermos.
Old Tart [soft]: You came back in for me. Didn't have to.
Ralsei [soft]: Pip would've been very sad. I would've been very sad. Fizz would've been angry, which is how Fizz is sad.
Old Tart [laughing]: Ha. You're not wrong.
(pause 2.0)
Old Tart [quiet]: I was greener than Fizz once. You wouldn't believe it.
Ralsei [quiet]: I believe it.
Old Tart: First week on the line I bit a foreman. Not hard. Just to make a point.
(pause 1.6)
Old Tart [tired]: Then you do the shift. Then the next one. Steam gets in your coat. Sugar gets in your coat.
Old Tart: You start rounding off. Edges go. Then one day some new kid says you smell nice, and you about cry.
(pause 2.4)
Ralsei [sad]: ...Because sweet means --
Old Tart [quiet]: Means they're nearly done with you. That's what the kids think, anyhow.
Old Tart [soft]: They're not wrong. Much.
* She unscrews the thermos. It's empty. She screws the lid back on anyway.
(pause 2.0)
Old Tart [tired]: There was a girl on the line with me. Taffy-colored. Lemmy draws a bit like she did.
Old Tart [quiet]: She went sweet one winter. Then she went home. Then she didn't write.
Ralsei [quiet]: I'm sorry.
Old Tart: Eh. Long time ago. I'm just telling you why I don't hear the bell.
(pause 1.8)
Old Tart [soft]: Fizz is going to call a vote. About walking off. You should be there. They listen to you more than you think.
Ralsei [worried]: Me? Oh. Oh, no, I'm just -- I mostly say sorry.
Old Tart [laughing]: That's why.
-> ch4_start

# ---------------------------------------------------------------------------
# The strike vote
# ---------------------------------------------------------------------------

== strike_vote
@music none
* The break room. Two dozen kids on syrup drums and crates. Someone has written VOTE on a wrapper and taped it up.
Fizz [determined]: Okay. Gingerbread crashed, they cut our wages. Gingerbread went up, they cut our wages. See it yet?
Kid [angry]: We walk, the refinery stops, the market stops. They'd have to listen.
Kid [scared]: We walk and the Glaze comes and there's no roof. Where do we sleep?
Pip [quiet]: I don't want to go sweet. Not on a belt.
Kid [quiet]: I'm pink. My poster says thank you. I'm walking anyway.
(pause 1.6)
* Lemmy holds up a wrapper. It's the whole line, every kid, in full color. Even Old Tart.
Fizz [quiet]: ...Okay. Okay, Lemmy.
Fizz: Flyer. Scarf. You've seen the sky from up there. What do we do?
Ralsei [worried]: I -- oh. Um. It's not my vote. But they asked you, so... what do you think?
> Strike. Walk off the line tonight. -> strike_now
> Wait. Fix the roof first, then walk. -> strike_wait
> Take it to the market. Make them pay to keep you. -> strike_market

== strike_now
Fizz [determined]: Tonight, then.
* The whistle blows for shift change and nobody moves. The conveyor runs empty for a long time, clanking.
Pip [happy]: It's so QUIET.
Old Tart [soft]: Thirty years. Never once heard it run empty.
* On the gate board, SOUR LINE LABOR goes dark. Then everything else starts to wobble.
-> ch5_start

== strike_wait
Fizz [tired]: Wait. Sure. We're good at waiting.
Ralsei [worried]: I'm sorry. I just want there to be a roof when you walk out. So you can walk back in, if you ever want.
(pause 1.0)
Fizz [quiet]: ...Yeah. Okay. That's annoyingly fair.
* That night the kids patch the roof with wafer sheets. Nobody's paid for it. Everybody shows up.
-> ch5_start

== strike_market
Ralsei [determined]: If the market only listens to numbers... then the line has to be a number it can't ignore.
Fizz [laughing]: You're scarier than you look, scarf.
* You put everything you have into Sour Line Labor, the ticker nobody was allowed to buy. It starts to climb.
Pip: Are we rich? Are WE the market now?
Old Tart [quiet]: Careful. That's how it starts.
-> ch5_start

# ---------------------------------------------------------------------------
# Finale setup: the Sugar Moon
# ---------------------------------------------------------------------------

== sugar_moon
@music crash
* Three nights later. The Sugar Moon is closer. Close enough to see the seams.
Ralsei [quiet]: It's not a moon. It's a bowl. Upside down. There are lights moving around inside.
Pip [scared]: Is it looking at us?
Fizz [quiet]: It's looking at the refinery.
* The gate board flips on its own. Every ticker, all at once, to the same new name.
* GLAZE HOLDINGS. UP. And under it, new rows nobody asked for. PINK, UP. BLUE RASPBERRY AND LIME, DELISTED.
Fizz [quiet]: Delisted. Can you delist a color? Is that a thing you can do?
(pause 2.0)
Ralsei [scared]: Oh. Oh no. It's buying.
Old Tart [tired]: Course it is. Sky's good for business.
* Something lowers from the underside of the Sugar Moon. Not frosting. A long pale cable, swinging slow, toward the smokestacks.
Lemmy [quiet]: ...i'm gonna need more wrappers.
Ralsei [determined]: Can you fly higher than that?
(pause 1.2)
Ralsei [worried]: You don't have to answer now. Sorry. Yes you do. Please answer quickly.
-> ch5_cable

== world1_end
@card
@music end
* End of World 1.
* The cable is gone back up into the dark. Somewhere inside the Sugar Moon, a bell rings every four minutes.
