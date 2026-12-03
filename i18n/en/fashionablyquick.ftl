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

## Categories (category-<id>)

category-tops = Tops
category-bottoms = Trousers / jeans
category-shorts = Shorts
category-skirts = Skirts
category-onepiece = Dresses & one-pieces
category-outerwear = Jackets & coats (outer layers)
category-footwear = Shoes
category-accessories = Accessories
category-intimates = Base layers & intimates
category-activewear = Activewear
category-swimwear = Swimwear
category-sleepwear = Sleepwear
category-face = Face makeup
category-eyes = Eyes & brows
category-lips = Lips
category-nails = Nails
category-skincare = Skin & body care
category-hair = Hair & grooming
category-fragrance = Fragrance
category-tools = Beauty tools
category-other = Other

## Built-in styles (style-<lowercase name>)

style-classic = Classic
style-minimalist = Minimalist
style-casual = Casual
style-streetwear = Streetwear
style-cottagecore = Cottagecore
style-alternative = Alternative
style-vintage = Vintage
style-romantic = Romantic
style-sporty = Sporty
style-formal = Formal
style-bohemian = Bohemian
style-gothic = Gothic
style-preppy = Preppy
style-techwear = Techwear

## Outfit cohesion (cohesion-<key>, cohesion-<key>-description)

cohesion-free-mix = Free mix
cohesion-free-mix-description = Mix freely; style and color do not limit the result.
cohesion-relaxed = Relaxed
cohesion-relaxed-description = Keep a loose connection with room for unexpected combinations.
cohesion-balanced = Balanced
cohesion-balanced-description = Balance a shared style with a harmonious color palette.
cohesion-coordinated = Coordinated
cohesion-coordinated-description = Favor closely related styles and a deliberate palette.
cohesion-closely-matched = Closely matched
cohesion-closely-matched-description = Require matching style tags and a close fit to your color direction.

## Color harmony (harmony-<name>)

harmony-automatic = Automatic harmony
harmony-tonal = Tonal · similar hues
harmony-analogous = Analogous · neighboring hues
harmony-complementary = Complementary · opposite hues
harmony-triadic = Triadic · three color families

## Generation results

generation-notice-no-match = No outfit generated: no match was found for all selected parameters. Lower Outfit cohesion, adjust your choices, or enable Allow closest match.
generation-notice-closest-match = This outfit did not meet all parameters; this is the closest available match.
generation-reason-inventory-only = Uses only your available inventory.
# $level (String): cohesion level name. $percent (Number): its threshold.
generation-reason-cohesion = Outfit cohesion: { $level } ({ $percent }%).
# $style, $color (Number): weakest style and color scores, percent.
generation-reason-scores = Style connection { $style }% · color harmony { $color }% (styling estimates).
generation-reason-bounded = Search is bounded; another seed may find a different combination.

## Shortfalls (shortfall-<missing>)

shortfall-top = Top
shortfall-bottom = Lower-half piece
shortfall-onepiece = One-piece
shortfall-outerwear = Jacket or coat
shortfall-footwear = Shoes
shortfall-accessory = Accessory
shortfall-style-cohesion = Style cohesion
shortfall-color-harmony = Color harmony
shortfall-requested-occasion = Requested occasion
shortfall-requested-lower-half-type = Requested lower-half type
shortfall-total-clothing-piece-count = Total clothing-piece count

## Generation errors

generation-error-duplicate-lock = Each locked item can be selected only once.
generation-error-lock-unavailable = A locked item is missing, unavailable, expired, or excluded. Unlock it or change its availability.
# $required (Number): pieces the layer counts need.
generation-error-layers-exceed-pieces = Layer counts require { $required } pieces; increase the total or reduce layers.
generation-error-onepiece-with-separates = Choose a one-piece or separate upper and lower pieces. Set shirts and bottoms to zero for a one-piece.
generation-error-lock-without-layer = A locked item has no requested clothing layer. Change its category or unlock it.
generation-error-locks-exceed-count = Locked items exceed the requested count for that layer. Unlock a piece or increase that count.
generation-error-cosmetic-lock-disabled = A locked cosmetic conflicts with cosmetics being disabled.
generation-error-lock-lower-type-mismatch = A locked lower-half piece does not match the requested type.

## Validation (validation-<code>)

validation-required = Required.
validation-too-long = Too long.
validation-too-many = Too many entries.
validation-invalid-color = Use a color like #a1b2c3.
validation-invalid-date = Use a real date.
validation-unknown-category = Unknown category.
validation-invalid-id = Invalid identifier.
validation-duplicate = Listed twice.
validation-out-of-range = Out of range.
validation-invalid-choice = Choose one of the listed options.
validation-unknown-measurement = Unknown measurement.
validation-consent-required = Tap Explore to search online.
