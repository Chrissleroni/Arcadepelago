from dataclasses import dataclass

from Options import Choice, DefaultOnToggle, OptionDict, OptionList, PerGameCommonOptions, Range, Toggle


class SlotOwners(OptionDict):
    """Who plays which slots. Map each owner (a person) to the list of slot names they play.
    Every slot of the multiworld (other than the PartyLock slot) should appear exactly once.
    Example:  Alex: [Alex_Checks, Alex_Yacht]   Sam: [Sam_Bump, Sam_Quest]"""
    display_name = "Slot owners"
    default = {}


class StartingSlots(OptionList):
    """Slots that are unlocked from the start. Leave empty to let the generator pick
    'starting_unlocked_per_owner' slots for every owner."""
    display_name = "Starting slots"
    default = []


class StartingUnlockedPerOwner(Range):
    """How many slots each owner starts with when 'starting_slots' is empty."""
    display_name = "Starting unlocked per owner"
    range_start = 1
    range_end = 5
    default = 1


class MultipleUnlockCopies(Toggle):
    """Place several copies of every unlock item in different worlds, so a person can never be
    stuck waiting on one single check. Any one copy opens the slot."""
    display_name = "Multiple unlock copies"
    default = 0


class UnlockItemCopies(Range):
    """How many copies of each unlock item, when 'multiple_unlock_copies' is on."""
    display_name = "Unlock item copies"
    range_start = 2
    range_end = 10
    default = 2


class OwnerPace(OptionDict):
    """Relative speed of each owner (checks per hour, any positive number). Used only to balance
    the schedule. Owners not listed use 1."""
    display_name = "Owner pace"
    default = {}


class UnlockOrder(Choice):
    """In which order an owner's locked slots get unlocked."""
    display_name = "Unlock order"
    option_listed = 0
    option_shuffled = 1
    option_smallest_first = 2
    option_largest_first = 3
    default = 1


class KeyDepthMinPercent(Range):
    """Earliest point (percent of a world's locations, ordered by how deep they are) where an
    unlock item may be placed. 0 allows the very first checks."""
    display_name = "Key depth minimum percent"
    range_start = 0
    range_end = 100
    default = 0


class KeyDepthMaxPercent(Range):
    """Latest point where an unlock item may be placed. Low values hand out keys early (fast,
    even unlocking); high values hide them deeper in games."""
    display_name = "Key depth maximum percent"
    range_start = 1
    range_end = 100
    default = 40


class MaxKeysPerWorld(Range):
    """At most this many unlock items are hosted by one world (relaxed if impossible)."""
    display_name = "Max keys per world"
    range_start = 1
    range_end = 20
    default = 2


class PlacementAttempts(Range):
    """How many candidate schedules are simulated; the most balanced one is used."""
    display_name = "Placement attempts"
    range_start = 1
    range_end = 5000
    default = 300


class AutoHintLockedItems(DefaultOnToggle):
    """Tell clients that unlock items should not be hinted automatically (informational)."""
    display_name = "Auto hint locked items"


@dataclass
class PartyLockOptions(PerGameCommonOptions):
    slot_owners: SlotOwners
    starting_slots: StartingSlots
    starting_unlocked_per_owner: StartingUnlockedPerOwner
    multiple_unlock_copies: MultipleUnlockCopies
    unlock_item_copies: UnlockItemCopies
    owner_pace: OwnerPace
    unlock_order: UnlockOrder
    key_depth_min_percent: KeyDepthMinPercent
    key_depth_max_percent: KeyDepthMaxPercent
    max_keys_per_world: MaxKeysPerWorld
    placement_attempts: PlacementAttempts
    auto_hint_locked_items: AutoHintLockedItems
