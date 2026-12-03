# Inventory taxonomy and attributes

This is a broad starter vocabulary, not a claim to list every fashion or cosmetic product. Store stable category IDs separately from localized labels. Permit “other” plus a custom label at every branch, custom tags, and later taxonomy migrations without rewriting user terminology. Multiple style tags are allowed; do not force a single aesthetic.

## Families and subcategories

| Family | Initial categories/examples |
| --- | --- |
| Tops | T-shirt, tank/camisole, blouse, shirt, polo, tunic, sweater, cardigan, sweatshirt, hoodie, vest, bodysuit |
| Bottoms | Jeans, trousers, leggings, shorts, skirt, skort, joggers, sweatpants |
| One-piece | Dress, jumpsuit, romper, overalls, coordinated set |
| Outerwear | Jacket, coat, blazer, trench, parka, raincoat, cape/poncho, insulated vest |
| Base/intimate | Underwear, bra/bralette, binder, undershirt, shapewear, thermal, slip, hosiery/socks |
| Activity | Swimwear, sportswear, dancewear, protective/workwear, sleepwear, lounge set |
| Footwear | Sneakers, boots, flats, heels, sandals, loafers, formal shoes, slippers, activity-specific footwear |
| Accessories | Bag, belt, scarf, headwear, gloves, eyewear, watch, tie, jewelry, hair accessory, pin/brooch, mobility/protective accessory |
| Face cosmetics | Primer, foundation, skin tint, concealer, corrector, powder, blush, bronzer, contour, highlighter, setting spray |
| Eye/brow cosmetics | Shadow, liner, mascara, brow pencil/powder/gel, lashes, lash adhesive, eye primer |
| Lip cosmetics | Lipstick, stain, tint, gloss, liner, balm, lip primer |
| Nail cosmetics | Polish, base/top coat, nail art, press-on nails, adhesive, remover |
| Skin/body care | Cleanser, moisturizer, serum, toner, exfoliant, mask, body lotion/oil, sunscreen, deodorant, self-tanner, body makeup |
| Hair/grooming | Shampoo, conditioner, styling cream/gel/mousse, spray, oil, color, beard care, shaving product |
| Fragrance | Perfume, cologne, eau de toilette, body mist, solid fragrance |
| Tools | Brush, sponge, applicator, curler, comb, beauty tool, reusable cosmetic accessory |
| Other/custom | User-defined product or wearable category |

Sets can reference components when users need individual outfit selection; do not both count a set and its component as distinct owned units without asking. A pair of shoes, earrings, or gloves normally counts as one inventory item.

## Shared fields
Required: name. Optional: category, brand, manufacturer/style code, description, user tags, aesthetic tags, primary image, availability, seasons, occasion tags, purchase date, notes, favorite. Quantity defaults to one; size/color variants are separate items. No price or acquisition information is required.

Colors: ordered list of up to eight sRGB hex colors with color-family labels and optional estimated proportions, plus pattern and finish. Primary color means largest visible area of the isolated item; accents are additional meaningful areas. Metallic, transparent, iridescent, multicolor, and unknown are valid descriptions and cannot always be represented by a flat swatch. Patterns include solid, stripe, check/plaid, floral, graphic, animal, polka dot, abstract, and custom. Do not treat background or skin pixels as garment colors. Keep color estimates distinct from manufacturer shade names.

Style starter tags: casual, classic, minimalist, formal, business, streetwear, sporty, vintage, preppy, bohemian, romantic, cottagecore, alternative, gothic, punk, grunge, techwear, maximalist, and custom. These are subjective editable descriptors, not industry-certified classifications. Occasion starter tags: everyday, work, school, interview, wedding/ceremony, party, date, performance, exercise, outdoor, travel, sleep/lounge, and custom. Users can express cultural/religious coverage requirements directly without the app guessing them.

## Apparel and accessory details
- Size label, size system/region, manufacturer size chart note; keep “M,” numeric sizes, and custom labels intact.
- Garment measurements with value, unit, measurement method, and notes: chest/bust, waist, hip, shoulder, sleeve, length, inseam, rise, leg opening, neck, and custom dimensions. Explicitly distinguish flat width from circumference.
- Material components: name plus optional percentage; lining separately; stretch unknown/none/low/medium/high. Accept unknown composition, mixtures, and trade names without pretending to identify fiber from a photo.
- Fit/cut, coverage, insulation, waterproofing, season, activity, care notes, and condition are optional user annotations. Do not infer protective certification.
- Shoe size system, label, width, optional internal length; accessory dimensions as relevant. Do not compare incompatible measurement methods.

## Cosmetic-specific details
Brand, product line, shade name/number, finish (matte/satin/dewy/gloss/shimmer/metallic/custom), form (liquid/cream/powder/gel/stick/spray/solid/custom), application area, optional coverage, user-entered ingredient text, label notes, quantity/unit, opened date, printed expiry date, period-after-opening months, remaining amount estimate, and personal avoid flags. Avoid flags influence suggestions but do not certify a product free of an ingredient.

Do not infer SPF protection, allergens, ingredient concentrations, batch validity, or expiration from package appearance. OCR text remains a candidate until reviewed. Sunscreen/SPF label values may be stored as label transcription, without efficacy advice. Expired or personally avoided products are excluded by default from generation; unknown expiry stays unknown and visible. Tools have their own availability/cleaning notes, not fictional shade or fabric requirements.

## Body profile
Optional bust/chest, waist, hip, shoulder width, height, inseam, sleeve/arm length, neck, foot length/width, and custom dimensions. Explain the measurement method for each. No weight, age, sex, or body photo is needed. Do not assign a universal “body type.”
