"""Visits a few NPCs of one town, each of another kind, to see whether recordings get their names, dialogs and prices."""

import re

from visit_npcs import Tour

MOST_NPCS = 8
# So many kinds of shops are enough
SHOPS = 4
# Seconds to look for them
SEARCH = 120

TITLE = re.compile(r"\[(.+)\]")
# In the title of an NPC, in English and German
SHOP = re.compile(r"merchant|trader|craft|collector|smith|armor|weapon|händler|handwerk|sammler|schmied|rüst|waffe", re.IGNORECASE)


def run(gw):
    Test(gw).run()


class Test(Tour):
    def __init__(self, gw):
        super().__init__(gw)
        self.names = {}
        # Titles, or models of those without one
        self.tried = set()

    def run(self):
        gw = self.gw
        gw.npc.watch_dialogs()
        end = gw.now() + SEARCH
        gw.step(1, 2, "Looking for shops")
        gw.fight.sweep(hunt=False, until=lambda: self.has_enough() or gw.now() > end)
        gw.step(2, 2, "Visiting NPCs")
        while len(self.tried) < MOST_NPCS and not self.is_late():
            self.check_map()
            self.look()
            npc = self.next_npc()
            if npc is None:
                break
            self.tried.add(self.kind(npc))
            self.try_to_visit(npc)
        self.report()

    def look(self):
        is_new = super().look()
        for npc in self.seen.values():
            if npc.id not in self.names:
                name = self.gw.npc.name(npc)
                if name:
                    self.names[npc.id] = name
        return is_new

    def has_enough(self):
        self.look()
        titles = {self.kind(npc) for npc in self.seen.values() if self.is_shop(npc)}
        return len(titles) >= SHOPS

    def kind(self, npc):
        title = TITLE.search(self.names.get(npc.id, ""))
        return title[1] if title else npc.model

    def is_shop(self, npc):
        kind = self.kind(npc)
        return isinstance(kind, str) and SHOP.search(kind) is not None

    def next_npc(self):
        """Shops first, and the nearest of them."""
        me = self.gw.agents.player()
        npcs = [npc for npc in self.seen.values() if self.kind(npc) not in self.tried]
        return min(npcs, key=lambda npc: (not self.is_shop(npc), me.distance_to(npc)), default=None)

    def go_home(self):
        super().go_home()
        self.names.clear()

    def report(self):
        gw = self.gw
        gw.info(
            f"{len(self.tried)} NPCs tried, {len(self.names)} of {len(self.seen)} names, {self.pages} pages of dialogs, "
            f"{self.traders} traders with prices, {self.left_out} options not chosen"
        )
        for what, count in (("names", self.names), ("dialogs", self.pages), ("prices of traders", self.traders)):
            if not count:
                gw.warn(f"No {what} arrived")
