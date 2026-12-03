# FashionablyQuick: English messages.
#
# Every user-facing string lives here and is looked up by its ID. Keep IDs stable: translations
# and code refer to them. Values use Fluent syntax (https://projectfluent.org/fluent/guide/).

## App

app-name = FashionablyQuick

## Navigation

nav-closet = Closet
nav-today = Today
nav-outfits = Outfits
nav-inspiration = Inspiration
nav-settings = Settings

## Common actions

action-save = Save
action-cancel = Cancel
action-delete = Delete
action-retry = Try again

## Closet

# $count (Number): how many items are in the closet.
closet-item-count =
    { $count ->
        [0] No items yet
        [one] { $count } item
       *[other] { $count } items
    }

## Errors

error-generic = Something went wrong. Your changes have not been lost.
