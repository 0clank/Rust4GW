"""Goes to all NPCs of a map and opens their dialogs and shops. The recording of the run writes down what they say and sell.

Outside, it kills all foes first: if an answer leads to another map after all, the vanquish is not lost.
"""

import re

# No more answers than this for one NPC
MOST_ANSWERS = 40
# Times it goes to the same NPC, for example after dying on the way
MOST_VISITS = 3
# Close enough to an NPC to go straight to it
NEAR = 300
# Ground this close counts as seen while the foes are looked for: they are recorded from further away
SEEN = 2000
# The run ends well before it would be given up
LAST_SECONDS = 90
NOTES = "npc_answers_that_travel"

# Of an answer with one of these words, only the text is written down: it can lead to another map, begin a fight, or cost
# something. Better one too many than one too few
RISKY = re.compile(
    r"\b("
    # English
    r"travel|take (me|us)|bring (me|us)|send (me|us)|sail|ferry|boat|ship|teleport|transport|passage|journey|voyage|"
    r"go to|go back|go there|return|enter|leave|depart|escort|follow|lead (me|us|the way)|let'?s|let us|ready|mission|"
    r"battle|fight|challenge|arena|begin|start|accept|yes|sure|of course|i'?ll|we'?ll|i will|we will|i do\b|do it|"
    r"gold|platinum|pay|donat|bribe|give|here (is|are)|here'?s|hand over|exchange|trade|faction|reward|hire|join|"
    r"learn|change|reset|remove|"
    # German
    r"reise|bring|schick|segel|fähr|boot\b|schiff|überfahrt|geh|zurück|betret|verlass|aufbrech|brech|begleit|folg|führ|"
    r"lasst uns|lass uns|auf geht|los\b|bereit|einsatz|kampf|kämpf|schlacht|herausforder|beginn|anfang|annehm|"
    r"nehme|akzeptier|ja\b|sicher|natürlich|klar|ich werde|wir werden|platin|zahl|bezahl|spend|bestech|geb|"
    r"hier (ist|sind)|überreich|tausch|handel|fraktion|belohnung|anheuer|beitret|lern|änder|wechsel|entfern"
    r")",
    re.IGNORECASE,
)

# Of answers about quests: to ask, to ask again, and to ask for the reward. None of them changes the quest log
# CampaignStory.au3: CampaignStoryQuestKind
HARMLESS_ABOUT_QUESTS = (0x03, 0x05, 0x06)


def run(gw):
    Tour(gw).run()


def is_risky(answer, text):
    if text is None:
        return True
    if 0x810000 <= answer <= 0xFFFFFF:
        return answer & 0xFF not in HARMLESS_ABOUT_QUESTS
    return RISKY.search(text) is not None


class LedAway(Exception):
    """An answer has led to another map."""


class Tour:
    def __init__(self, gw):
        self.gw = gw
        self.home = gw.map.id()
        self.is_outpost = gw.map.is_outpost()
        # All that were in sight, and how often each was visited
        self.seen = {}
        self.visits = {}
        self.done = set()
        self.left_out = 0
        # What was found: pages of dialogs, and traders with prices
        self.pages = 0
        self.traders = 0
        self.travelling = {tuple(pair) for pair in gw.notes.load(NOTES, [])}

    def run(self):
        gw = self.gw
        gw.npc.watch_dialogs()
        if not self.is_outpost:
            self.kill_all()
        while not self.is_late():
            self.check_map()
            self.look()
            npc = self.next_npc()
            if npc is None and self.is_outpost:
                gw.info("Looking for more NPCs")
                gw.fight.sweep(hunt=False, until=lambda: self.look() or self.is_late())
                npc = self.next_npc()
            if npc is None:
                break
            self.try_to_visit(npc)
        gw.info(f"{len(self.done)} NPCs visited, {self.left_out} options written down without choosing them")
        if self.next_npc() is not None:
            gw.warn("The time was too short for all NPCs")
        if not self.is_outpost and gw.party.is_hard_mode():
            gw.map.check_vanquished()

    def kill_all(self):
        gw = self.gw
        if not gw.party.is_hard_mode():
            gw.warn("This is normal mode: all foes are killed, but it does not count as a vanquish")

        def look():
            self.look()
            return self.is_late()

        gw.step(1, 2, "Killing all foes")
        if gw.party.is_hard_mode():
            # The game counts only the foes it has met, so none can be left before the whole map was seen
            gw.fight.sweep(hunt=False, cover=SEEN, until=look)
        gw.fight.sweep(until=look)
        gw.step(2, 2, "Visiting the NPCs")

    def is_late(self):
        return self.gw.time_left() <= LAST_SECONDS

    def check_map(self):
        if self.gw.map.id() != self.home:
            raise self.gw.Error("the player is on another map than at the beginning")

    def look(self):
        """Remembers the NPCs in sight. Whether there is a new one."""
        count = len(self.seen)
        for agent in self.gw.agents.all():
            if agent.kind == "living" and agent.allegiance == "npc" and not agent.is_dead:
                self.seen[agent.id] = agent
        return len(self.seen) > count

    def next_npc(self):
        """The nearest one that was not visited yet, where it was seen last."""
        me = self.gw.agents.player()
        npcs = [npc for npc in self.seen.values() if npc.id not in self.done and self.visits.get(npc.id, 0) < MOST_VISITS]
        return min(npcs, key=me.distance_to, default=None)

    def try_to_visit(self, npc):
        gw = self.gw
        self.visits[npc.id] = self.visits.get(npc.id, 0) + 1
        try:
            self.visit(npc)
            self.done.add(npc.id)
        except LedAway:
            self.go_home()
        except (gw.NotLoaded, gw.Unreadable, gw.Interrupted, gw.PartyWiped):
            raise
        except gw.Error as why:
            gw.warn(f"{self.name(npc)} could not be visited: {why}")
            if gw.agents.player().is_dead:
                gw.wait_until("somebody to revive the player", 120, lambda: not gw.agents.player().is_dead)

    def name(self, npc):
        return self.gw.npc.name(npc) or f"The NPC with model {npc.model}"

    def visit(self, npc):
        gw = self.gw
        gw.debug(f"Going to {self.name(npc)}")
        gw.move.go_to(npc.position, until=lambda: self.is_near(npc) or self.is_late())
        if gw.agents.foes_in_range(gw.EARSHOT) > 0:
            gw.fight.kill_foes()
        gw.npc.open(npc)
        self.pages += self.explore(npc)
        if gw.npc.ask_prices(npc):
            self.traders += 1
            gw.info(f"{self.name(npc)} has named the prices")
            # The recording waits for the names of the wares
            gw.sleep(4)

    def is_near(self, npc):
        return self.gw.agents.player().distance_to(self.gw.agents.agent(npc) or npc) < NEAR

    def explore(self, npc):
        """Opens each page once, and gives their number. Pages are told apart by their text and options."""
        gw = self.gw
        # How to get to each page, and what is still to be chosen there
        pages = {}
        answers = 0
        way = []
        page = gw.npc.dialog()
        while True:
            left = None
            if page is not None:
                key = (page[1], tuple(answer for answer, _ in page[2]))
                if key not in pages:
                    pages[key] = (way, self.worth_choosing(npc, page[2]))
                way, left = pages[key]
            if not left:
                # A dead end, so once more from the beginning to a page with something left
                target = next((it for it in pages.values() if it[1]), None)
                if target is None or answers + len(target[0]) >= MOST_ANSWERS:
                    break
                gw.npc.open(npc)
                for answer in target[0]:
                    self.answer(npc, answer)
                    answers += 1
                page = gw.npc.dialog()
                if page is None or pages.get((page[1], tuple(answer for answer, _ in page[2]))) is not target:
                    # The NPC says something else now
                    target[1].clear()
                    continue
                way, left = target
            if answers >= MOST_ANSWERS:
                break
            answer = left.pop(0)
            self.answer(npc, answer)
            answers += 1
            way = way + [answer]
            page = gw.npc.dialog()
        return len(pages)

    def worth_choosing(self, npc, offers):
        chosen = []
        for answer, text in offers:
            if is_risky(answer, text) or (npc.model, answer) in self.travelling:
                self.left_out += 1
                self.gw.debug(f"Not chosen: {answer:#x} {text}")
            else:
                chosen.append(answer)
        return chosen

    def answer(self, npc, answer):
        gw = self.gw
        gw.npc.answer([answer])
        gw.map.wait_loaded()
        if gw.map.id() != self.home:
            gw.warn(f"The answer {answer:#x} of {self.name(npc)} led to another map. It is not chosen again")
            self.travelling.add((npc.model, answer))
            gw.notes.save(NOTES, sorted(self.travelling))
            raise LedAway

    def go_home(self):
        gw = self.gw
        if not self.is_outpost:
            raise gw.Error("an answer led to another map, and there is no way back from here. Go back and start again")
        gw.travel.travel_to(self.home)
        # The same NPCs have other numbers now
        self.seen.clear()
        self.visits.clear()
        self.done.clear()
