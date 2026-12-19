export type IconSymbolCategory = "items" | "blocks" | "mobs" | "nature" | "food" | "logos";

export interface TextureSymbolDef {
	id: string;
	label: string;
	category: Exclude<IconSymbolCategory, "logos">;
	keywords: string;
	src: string;
}

/**
 * Real Minecraft textures extracted from the official Mojang client.jar
 * (see static/icons/minecraft/SOURCES.json for provenance). Item and block
 * textures are used directly, blocks are composed as isometric cubes from
 * their real faces, and mobs use the front of their real entity texture.
 * Assets are (c) Mojang; keeping them versioned is the project owner call.
 */
export const TEXTURE_SYMBOLS: TextureSymbolDef[] = [
	{ id: "diamond_sword", label: "Diamond Sword", category: "items", keywords: "espada diamante sword blade pvp", src: "/icons/minecraft/diamond_sword.png" },
	{ id: "netherite_sword", label: "Netherite Sword", category: "items", keywords: "espada netherita netherite sword blade", src: "/icons/minecraft/netherite_sword.png" },
	{ id: "golden_sword", label: "Golden Sword", category: "items", keywords: "espada ouro dourada golden sword", src: "/icons/minecraft/golden_sword.png" },
	{ id: "iron_sword", label: "Iron Sword", category: "items", keywords: "espada ferro iron sword", src: "/icons/minecraft/iron_sword.png" },
	{ id: "diamond_pickaxe", label: "Diamond Pickaxe", category: "items", keywords: "picareta diamante pickaxe mineracao mining", src: "/icons/minecraft/diamond_pickaxe.png" },
	{ id: "iron_pickaxe", label: "Iron Pickaxe", category: "items", keywords: "picareta ferro iron pickaxe mineracao", src: "/icons/minecraft/iron_pickaxe.png" },
	{ id: "netherite_pickaxe", label: "Netherite Pickaxe", category: "items", keywords: "picareta netherita netherite pickaxe", src: "/icons/minecraft/netherite_pickaxe.png" },
	{ id: "diamond_axe", label: "Diamond Axe", category: "items", keywords: "machado diamante axe madeira", src: "/icons/minecraft/diamond_axe.png" },
	{ id: "diamond_shovel", label: "Diamond Shovel", category: "items", keywords: "pa diamante shovel cavar", src: "/icons/minecraft/diamond_shovel.png" },
	{ id: "diamond_hoe", label: "Diamond Hoe", category: "items", keywords: "enxada diamante hoe fazenda farm", src: "/icons/minecraft/diamond_hoe.png" },
	{ id: "bow", label: "Bow", category: "items", keywords: "arco flecha bow arrow", src: "/icons/minecraft/bow.png" },
	{ id: "crossbow", label: "Crossbow", category: "items", keywords: "besta crossbow flecha", src: "/icons/minecraft/crossbow.png" },
	{ id: "trident", label: "Trident", category: "items", keywords: "tridente trident oceano", src: "/icons/minecraft/trident.png" },
	{ id: "ender_pearl", label: "Ender Pearl", category: "items", keywords: "perola ender pearl teleport", src: "/icons/minecraft/ender_pearl.png" },
	{ id: "heart_of_the_sea", label: "Heart of the Sea", category: "items", keywords: "coracao mar heart sea oceano conduit", src: "/icons/minecraft/heart_of_the_sea.png" },
	{ id: "slimeball", label: "Slimeball", category: "items", keywords: "bola slime slimeball verde", src: "/icons/minecraft/slimeball.png" },
	{ id: "nether_star", label: "Nether Star", category: "items", keywords: "estrela nether star beacon", src: "/icons/minecraft/nether_star.png" },
	{ id: "diamond", label: "Diamond", category: "items", keywords: "diamante diamond gema gem", src: "/icons/minecraft/diamond.png" },
	{ id: "amethyst_shard", label: "Amethyst Shard", category: "items", keywords: "fragmento ametista amethyst shard cristal", src: "/icons/minecraft/amethyst_shard.png" },
	{ id: "potion", label: "Potion", category: "items", keywords: "pocao potion brewing alquimia", src: "/icons/minecraft/potion.png" },
	{ id: "blaze_rod", label: "Blaze Rod", category: "items", keywords: "vara blaze rod fogo", src: "/icons/minecraft/blaze_rod.png" },
	{ id: "enchanted_book", label: "Enchanted Book", category: "items", keywords: "livro encantado enchanted book encantamento", src: "/icons/minecraft/enchanted_book.png" },
	{ id: "compass", label: "Compass", category: "items", keywords: "bussola compass norte", src: "/icons/minecraft/compass.png" },
	{ id: "recovery_compass", label: "Recovery Compass", category: "items", keywords: "bussola recuperacao recovery compass morte", src: "/icons/minecraft/recovery_compass.png" },
	{ id: "clock", label: "Clock", category: "items", keywords: "relogio clock hora dia noite", src: "/icons/minecraft/clock.png" },
	{ id: "water_bucket", label: "Water Bucket", category: "items", keywords: "balde agua water bucket", src: "/icons/minecraft/water_bucket.png" },
	{ id: "lava_bucket", label: "Lava Bucket", category: "items", keywords: "balde lava bucket magma", src: "/icons/minecraft/lava_bucket.png" },
	{ id: "fishing_rod", label: "Fishing Rod", category: "items", keywords: "vara pesca fishing rod peixe", src: "/icons/minecraft/fishing_rod.png" },
	{ id: "shears", label: "Shears", category: "items", keywords: "tesoura shears la ovelha", src: "/icons/minecraft/shears.png" },
	{ id: "torch", label: "Torch", category: "items", keywords: "tocha torch luz fogo", src: "/icons/minecraft/torch.png" },
	{ id: "elytra", label: "Elytra", category: "items", keywords: "elytra asa asas wings voar fly", src: "/icons/minecraft/elytra.png" },
	{ id: "totem", label: "Totem of Undying", category: "items", keywords: "totem undying imortal", src: "/icons/minecraft/totem.png" },
	{ id: "emerald", label: "Emerald", category: "items", keywords: "esmeralda emerald gema villager", src: "/icons/minecraft/emerald.png" },
	{ id: "bone", label: "Bone", category: "items", keywords: "osso bone cachorro lobo", src: "/icons/minecraft/bone.png" },
	{ id: "netherite_ingot", label: "Netherite Ingot", category: "items", keywords: "barra netherita ingot netherite", src: "/icons/minecraft/netherite_ingot.png" },
	{ id: "gold_ingot", label: "Gold Ingot", category: "items", keywords: "barra ouro gold ingot dourada", src: "/icons/minecraft/gold_ingot.png" },
	{ id: "iron_ingot", label: "Iron Ingot", category: "items", keywords: "barra ferro iron ingot", src: "/icons/minecraft/iron_ingot.png" },
	{ id: "redstone", label: "Redstone", category: "items", keywords: "redstone po dust circuito", src: "/icons/minecraft/redstone.png" },
	{ id: "lantern", label: "Lantern", category: "items", keywords: "lanterna lantern luz", src: "/icons/minecraft/lantern.png" },
	{ id: "music_disc", label: "Music Disc", category: "items", keywords: "disco musica music disc jukebox", src: "/icons/minecraft/music_disc.png" },
	{ id: "arrow", label: "Arrow", category: "items", keywords: "flecha arrow arco tiro projetil", src: "/icons/minecraft/arrow.png" },
	{ id: "mace", label: "Mace", category: "items", keywords: "maca mace clava pesada breeze trial", src: "/icons/minecraft/mace.png" },
	{ id: "spyglass", label: "Spyglass", category: "items", keywords: "luneta spyglass telescopio zoom olhar", src: "/icons/minecraft/spyglass.png" },
	{ id: "map", label: "Map", category: "items", keywords: "mapa map exploracao tesouro papel", src: "/icons/minecraft/map.png" },
	{ id: "name_tag", label: "Name Tag", category: "items", keywords: "etiqueta nome name tag renomear", src: "/icons/minecraft/name_tag.png" },
	{ id: "firework_rocket", label: "Firework Rocket", category: "items", keywords: "foguete fogos artificio firework rocket elytra", src: "/icons/minecraft/firework_rocket.png" },
	{ id: "eye_of_ender", label: "Eye of Ender", category: "items", keywords: "olho ender eye portal fortaleza", src: "/icons/minecraft/eye_of_ender.png" },
	{ id: "trial_key", label: "Trial Key", category: "items", keywords: "chave trial key camara tesouro cobre", src: "/icons/minecraft/trial_key.png" },
	{ id: "grass_block_cube", label: "Grass Block", category: "blocks", keywords: "grama terra grass block bloco", src: "/icons/minecraft/grass_block_cube.png" },
	{ id: "stone", label: "Stone", category: "blocks", keywords: "pedra stone bloco", src: "/icons/minecraft/stone.png" },
	{ id: "oak_log", label: "Oak Log", category: "blocks", keywords: "tronco madeira oak log carvalho", src: "/icons/minecraft/oak_log.png" },
	{ id: "oak_planks", label: "Oak Planks", category: "blocks", keywords: "tabuas madeira oak planks carvalho", src: "/icons/minecraft/oak_planks.png" },
	{ id: "obsidian", label: "Obsidian", category: "blocks", keywords: "obsidiana obsidian portal", src: "/icons/minecraft/obsidian.png" },
	{ id: "diamond_block", label: "Diamond Block", category: "blocks", keywords: "bloco diamante diamond block", src: "/icons/minecraft/diamond_block.png" },
	{ id: "gold_block", label: "Gold Block", category: "blocks", keywords: "bloco ouro gold block dourado", src: "/icons/minecraft/gold_block.png" },
	{ id: "netherite_block", label: "Netherite Block", category: "blocks", keywords: "bloco netherita netherite block", src: "/icons/minecraft/netherite_block.png" },
	{ id: "glowstone", label: "Glowstone", category: "blocks", keywords: "pedra luminosa glowstone luz nether", src: "/icons/minecraft/glowstone.png" },
	{ id: "sea_lantern", label: "Sea Lantern", category: "blocks", keywords: "lanterna marinha sea lantern oceano", src: "/icons/minecraft/sea_lantern.png" },
	{ id: "amethyst_block", label: "Amethyst Block", category: "blocks", keywords: "bloco ametista amethyst cristal", src: "/icons/minecraft/amethyst_block.png" },
	{ id: "moss_block", label: "Moss Block", category: "blocks", keywords: "bloco musgo moss verde", src: "/icons/minecraft/moss_block.png" },
	{ id: "bookshelf", label: "Bookshelf", category: "blocks", keywords: "estante livros bookshelf biblioteca", src: "/icons/minecraft/bookshelf.png" },
	{ id: "tnt", label: "TNT", category: "blocks", keywords: "tnt explosivo bloco dinamite", src: "/icons/minecraft/tnt.png" },
	{ id: "ender_chest", label: "Ender Chest", category: "blocks", keywords: "bau ender chest", src: "/icons/minecraft/ender_chest.png" },
	{ id: "barrel", label: "Barrel", category: "blocks", keywords: "barril barrel armazenamento", src: "/icons/minecraft/barrel.png" },
	{ id: "crafting_table", label: "Crafting Table", category: "blocks", keywords: "bancada crafting table trabalho", src: "/icons/minecraft/crafting_table.png" },
	{ id: "beacon", label: "Beacon", category: "blocks", keywords: "sinalizador beacon feixe luz", src: "/icons/minecraft/beacon.png" },
	{ id: "spawner", label: "Spawner", category: "blocks", keywords: "gerador spawner mob dungeon", src: "/icons/minecraft/spawner.png" },
	{ id: "command_block", label: "Command Block", category: "blocks", keywords: "bloco comando command block", src: "/icons/minecraft/command_block.png" },
	{ id: "pumpkin", label: "Pumpkin", category: "blocks", keywords: "abobora pumpkin fazenda", src: "/icons/minecraft/pumpkin.png" },
	{ id: "jack_o_lantern", label: "Jack o'Lantern", category: "blocks", keywords: "abobora lantern jack halloween luz", src: "/icons/minecraft/jack_o_lantern.png" },
	{ id: "bricks", label: "Bricks", category: "blocks", keywords: "tijolo tijolos parede brick wall construcao", src: "/icons/minecraft/bricks.png" },
	{ id: "cobblestone", label: "Cobblestone", category: "blocks", keywords: "pedregulho pedra cobble cobblestone", src: "/icons/minecraft/cobblestone.png" },
	{ id: "ice", label: "Ice", category: "blocks", keywords: "gelo ice frio congelado neve", src: "/icons/minecraft/ice.png" },
	{ id: "bedrock", label: "Bedrock", category: "blocks", keywords: "rocha mae bedrock base indestrutivel", src: "/icons/minecraft/bedrock.png" },
	{ id: "hay_bale", label: "Hay Bale", category: "blocks", keywords: "feno palha hay bale fazenda trigo", src: "/icons/minecraft/hay_bale.png" },
	{ id: "honey_block", label: "Honey Block", category: "blocks", keywords: "mel bloco honey abelha doce", src: "/icons/minecraft/honey_block.png" },
	{ id: "slime_block", label: "Slime Block", category: "blocks", keywords: "slime bloco gelatina verde pulo", src: "/icons/minecraft/slime_block.png" },
	{ id: "lapis_block", label: "Lapis Block", category: "blocks", keywords: "lapis lazuli azul bloco encantamento", src: "/icons/minecraft/lapis_block.png" },
	{ id: "quartz_block", label: "Quartz Block", category: "blocks", keywords: "quartzo branco pilar quartz construcao", src: "/icons/minecraft/quartz_block.png" },
	{ id: "copper_block", label: "Copper Block", category: "blocks", keywords: "cobre copper oxidado bloco", src: "/icons/minecraft/copper_block.png" },
	{ id: "magma_block", label: "Magma Block", category: "blocks", keywords: "magma lava quente nether bloco", src: "/icons/minecraft/magma_block.png" },
	{ id: "sculk", label: "Sculk", category: "blocks", keywords: "sculk escuro profundezas warden bloco", src: "/icons/minecraft/sculk.png" },
	{ id: "creeper", label: "Creeper", category: "mobs", keywords: "creeper mob explosivo verde", src: "/icons/minecraft/creeper.png" },
	{ id: "enderman", label: "Enderman", category: "mobs", keywords: "enderman mob end roxo", src: "/icons/minecraft/enderman.png" },
	{ id: "skeleton", label: "Skeleton", category: "mobs", keywords: "esqueleto skeleton mob caveira", src: "/icons/minecraft/skeleton.png" },
	{ id: "wither_skeleton", label: "Wither Skeleton", category: "mobs", keywords: "wither esqueleto skeleton nether", src: "/icons/minecraft/wither_skeleton.png" },
	{ id: "slime", label: "Slime", category: "mobs", keywords: "slime mob verde gelatina", src: "/icons/minecraft/slime.png" },
	{ id: "pig", label: "Pig", category: "mobs", keywords: "porco pig mob rosa", src: "/icons/minecraft/pig.png" },
	{ id: "cow", label: "Cow", category: "mobs", keywords: "vaca cow mob leite", src: "/icons/minecraft/cow.png" },
	{ id: "sheep", label: "Sheep", category: "mobs", keywords: "ovelha sheep mob la", src: "/icons/minecraft/sheep.png" },
	{ id: "chicken", label: "Chicken", category: "mobs", keywords: "galinha chicken mob ovo", src: "/icons/minecraft/chicken.png" },
	{ id: "wolf", label: "Wolf", category: "mobs", keywords: "lobo wolf cachorro dog mob", src: "/icons/minecraft/wolf.png" },
	{ id: "cat", label: "Cat", category: "mobs", keywords: "gato cat mob ocelot", src: "/icons/minecraft/cat.png" },
	{ id: "bee", label: "Bee", category: "mobs", keywords: "abelha bee mob mel", src: "/icons/minecraft/bee.png" },
	{ id: "spider", label: "Spider", category: "mobs", keywords: "aranha spider mob olhos vermelhos", src: "/icons/minecraft/spider.png" },
	{ id: "blaze", label: "Blaze", category: "mobs", keywords: "blaze mob nether fogo amarelo", src: "/icons/minecraft/blaze.png" },
	{ id: "wither", label: "Wither", category: "mobs", keywords: "wither boss chefe nether", src: "/icons/minecraft/wither.png" },
	{ id: "ender_dragon", label: "Ender Dragon", category: "mobs", keywords: "dragao ender dragon boss chefe end", src: "/icons/minecraft/ender_dragon.png" },
	{ id: "warden", label: "Warden", category: "mobs", keywords: "warden guardiao sculk boss deep dark", src: "/icons/minecraft/warden.png" },
	{ id: "villager", label: "Villager", category: "mobs", keywords: "aldeao villager mob comercio esmeralda", src: "/icons/minecraft/villager.png" },
	{ id: "iron_golem", label: "Iron Golem", category: "mobs", keywords: "golem ferro iron golem vila", src: "/icons/minecraft/iron_golem.png" },
	{ id: "axolotl", label: "Axolotl", category: "mobs", keywords: "axolote axolotl mob rosa agua", src: "/icons/minecraft/axolotl.png" },
	{ id: "panda", label: "Panda", category: "mobs", keywords: "panda mob bambu urso", src: "/icons/minecraft/panda.png" },
	{ id: "zombie", label: "Zombie", category: "mobs", keywords: "zumbi zombie morto vivo monstro", src: "/icons/minecraft/zombie.png" },
	{ id: "ghast", label: "Ghast", category: "mobs", keywords: "ghast fantasma nether choro fogo", src: "/icons/minecraft/ghast.png" },
	{ id: "shulker", label: "Shulker", category: "mobs", keywords: "shulker caixa end concha roxo", src: "/icons/minecraft/shulker.png" },
	{ id: "phantom", label: "Phantom", category: "mobs", keywords: "phantom fantasma noite voo insonia insonia", src: "/icons/minecraft/phantom.png" },
	{ id: "guardian", label: "Guardian", category: "mobs", keywords: "guardiao guardian oceano templo peixe olho", src: "/icons/minecraft/guardian.png" },
	{ id: "frog", label: "Frog", category: "mobs", keywords: "sapo frog pantano verde pulo", src: "/icons/minecraft/frog.png" },
	{ id: "breeze", label: "Breeze", category: "mobs", keywords: "breeze brisa vento trial camara", src: "/icons/minecraft/breeze.png" },
	{ id: "piglin", label: "Piglin", category: "mobs", keywords: "piglin porco nether ouro focinho", src: "/icons/minecraft/piglin.png" },
	{ id: "oak_sapling", label: "Oak Sapling", category: "nature", keywords: "muda carvalho sapling arvore planta", src: "/icons/minecraft/oak_sapling.png" },
	{ id: "poppy", label: "Poppy", category: "nature", keywords: "papoula poppy flor vermelha", src: "/icons/minecraft/poppy.png" },
	{ id: "sunflower", label: "Sunflower", category: "nature", keywords: "girassol sunflower flor amarela", src: "/icons/minecraft/sunflower.png" },
	{ id: "red_mushroom", label: "Red Mushroom", category: "nature", keywords: "cogumelo vermelho mushroom", src: "/icons/minecraft/red_mushroom.png" },
	{ id: "cactus", label: "Cactus", category: "nature", keywords: "cacto cactus deserto", src: "/icons/minecraft/cactus.png" },
	{ id: "bamboo", label: "Bamboo", category: "nature", keywords: "bambu bamboo panda", src: "/icons/minecraft/bamboo.png" },
	{ id: "chorus_flower", label: "Chorus Flower", category: "nature", keywords: "flor chorus chorus flower end", src: "/icons/minecraft/chorus_flower.png" },
	{ id: "glow_berries", label: "Glow Berries", category: "nature", keywords: "bagas luminosas glow berries caverna", src: "/icons/minecraft/glow_berries.png" },
	{ id: "lily_pad", label: "Lily Pad", category: "nature", keywords: "vitoria regia lily pad lagoa", src: "/icons/minecraft/lily_pad.png" },
	{ id: "dandelion", label: "Dandelion", category: "nature", keywords: "dente leao dandelion flor amarela", src: "/icons/minecraft/dandelion.png" },
	{ id: "wither_rose", label: "Wither Rose", category: "nature", keywords: "rosa wither preta flor murcha", src: "/icons/minecraft/wither_rose.png" },
	{ id: "torchflower", label: "Torchflower", category: "nature", keywords: "flor tocha torchflower laranja arqueologia", src: "/icons/minecraft/torchflower.png" },
	{ id: "sugar_cane", label: "Sugar Cane", category: "nature", keywords: "cana acucar sugar cane papel verde", src: "/icons/minecraft/sugar_cane.png" },
	{ id: "honey_bottle", label: "Honey Bottle", category: "food", keywords: "garrafa mel honey bottle", src: "/icons/minecraft/honey_bottle.png" },
	{ id: "milk_bucket", label: "Milk Bucket", category: "food", keywords: "balde leite milk bucket", src: "/icons/minecraft/milk_bucket.png" },
	{ id: "golden_apple", label: "Golden Apple", category: "food", keywords: "maca dourada golden apple gapple", src: "/icons/minecraft/golden_apple.png" },
	{ id: "enchanted_golden_apple", label: "Enchanted Golden Apple", category: "food", keywords: "maca dourada encantada enchanted golden apple notch", src: "/icons/minecraft/enchanted_golden_apple.png" },
	{ id: "apple", label: "Apple", category: "food", keywords: "maca apple fruta", src: "/icons/minecraft/apple.png" },
	{ id: "bread", label: "Bread", category: "food", keywords: "pao bread trigo", src: "/icons/minecraft/bread.png" },
	{ id: "cookie", label: "Cookie", category: "food", keywords: "biscoito cookie bolacha", src: "/icons/minecraft/cookie.png" },
	{ id: "steak", label: "Steak", category: "food", keywords: "bife steak carne cozida", src: "/icons/minecraft/steak.png" },
	{ id: "carrot", label: "Carrot", category: "food", keywords: "cenoura carrot", src: "/icons/minecraft/carrot.png" },
	{ id: "melon_slice", label: "Melon Slice", category: "food", keywords: "fatia melancia melon slice", src: "/icons/minecraft/melon_slice.png" },
	{ id: "cake", label: "Cake", category: "food", keywords: "bolo cake aniversario festa", src: "/icons/minecraft/cake.png" },
	{ id: "sweet_berries", label: "Sweet Berries", category: "food", keywords: "frutas doces sweet berries bagas vermelhas", src: "/icons/minecraft/sweet_berries.png" },
	{ id: "chorus_fruit", label: "Chorus Fruit", category: "food", keywords: "fruta chorus coro end teleporte roxa", src: "/icons/minecraft/chorus_fruit.png" },
	{ id: "pumpkin_pie", label: "Pumpkin Pie", category: "food", keywords: "torta abobora pumpkin pie fatia", src: "/icons/minecraft/pumpkin_pie.png" },
	{ id: "mushroom_stew", label: "Mushroom Stew", category: "food", keywords: "ensopado cogumelo mushroom stew tigela sopa", src: "/icons/minecraft/mushroom_stew.png" },
];

export interface FilterableIconSymbol {
	label: string;
	category: IconSymbolCategory;
	keywords: string;
}

function normalizeSearch(value: string): string {
	return value
		.toLowerCase()
		.normalize("NFD")
		.replace(/[\u0300-\u036f]/g, "");
}

const haystackCache = new WeakMap<FilterableIconSymbol, string>();

function haystack(symbol: FilterableIconSymbol): string {
	let cached = haystackCache.get(symbol);
	if (!cached) {
		cached = normalizeSearch(`${symbol.label} ${symbol.keywords}`);
		haystackCache.set(symbol, cached);
	}
	return cached;
}

export function filterIconSymbols<T extends FilterableIconSymbol>(
	symbols: T[],
	category: IconSymbolCategory | "all",
	query: string
): T[] {
	const tokens = normalizeSearch(query.trim()).split(/\s+/).filter(Boolean);
	return symbols.filter((symbol) => {
		if (category !== "all" && symbol.category !== category) return false;
		if (tokens.length === 0) return true;
		const text = haystack(symbol);
		return tokens.every((token) => text.includes(token));
	});
}
