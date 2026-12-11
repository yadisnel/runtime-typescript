"""The signs of machine-written prose, in Spanish and in English, that the site's text must not carry (spec 020 FR-034).

Every section of Wikipedia's «Signs of AI writing» (https://en.wikipedia.org/wiki/Wikipedia:Signs_of_AI_writing) is a
sign here with the id `WPn.m`, or an entry of NOT_FLAGGED that says why it is not matched in text and where it is
handled instead. The structural rules of the atbion projects, taken from zanabu-specs/scripts/detect-prose-tics.py, are
the `ON` signs, and the turns the owner rejected on Dentikos are the `AT` signs. Every sign applies to both languages.

    analyse(text, lang, kind) -> list[Hit]

`kind` is "mdx" for a page, "catalogue" for a JSON message catalogue (only its strings are read), "data" for the JSON
texts of the generated reference, which mark code with backticks, or "commit" for a commit message, where the signs of
edit summaries apply too.
"""
from __future__ import annotations

import json
import re
import statistics
from dataclasses import dataclass, field
from typing import Callable

KIND_MDX, KIND_CATALOGUE, KIND_COMMIT, KIND_DATA = "mdx", "catalogue", "commit", "data"
# A Markdown document, such as a specification: its first line, a level 1 heading, is its title.
KIND_MARKDOWN = "markdown"
LANGS = ("es", "en")


@dataclass(frozen=True)
class Hit:
    sign: str
    name: str
    excerpt: str


@dataclass(frozen=True)
class Sign:
    id: str
    name: str
    es: str | None = None
    en: str | None = None
    # Where the pattern looks: the prose, the headings, or the raw lines of the page.
    scope: str = "prose"
    kinds: tuple[str, ...] = (KIND_MDX, KIND_MARKDOWN, KIND_CATALOGUE, KIND_COMMIT, KIND_DATA)
    flags: int = re.I | re.M


def _alt(*words: str) -> str:
    return r"\b(?:" + "|".join(words) + r")\b"


SIGNS: list[Sign] = [
    # 2. Content
    Sign("WP2.1", "importancia inflada / significance inflation",
         es=_alt(r"desempeñ\w+ un papel (?:crucial|clave|fundamental|vital|importante|decisivo|esencial)",
                 r"(?:es|son|fue|supone) un (?:testimonio|recordatorio)", r"se erige(?:n)? como",
                 r"marca(?:n|ndo)? un (?:hito|antes y un después|punto de inflexión|cambio)", r"sienta(?:n)? las bases",
                 r"deja(?:n)? (?:una|su) huella", r"huella (?:imborrable|indeleble)", r"profundamente arraigad\w+",
                 r"punto de inflexión", r"panorama en (?:evolución|constante cambio)", r"punto focal",
                 r"subraya(?:n|ndo)? (?:su|la) (?:importancia|relevancia)", r"refleja(?:n)? (?:una )?tendencias? más amplias?",
                 r"simboliza(?:n|ndo)? (?:su|la)", r"allana(?:n|ndo)? el camino", r"representa(?:n)? un cambio",
                 r"un momento (?:clave|crucial|decisivo|histórico)", r"la distinción (?:importa|es importante) porque",
                 r"contribuye(?:n)? a (?:la|el)"),
         en=_alt(r"stands as", r"serves as", r"is a (?:testament|reminder)",
                 r"a (?:crucial|pivotal|vital|significant|key) (?:role|moment)",
                 r"(?:underscores?|highlights?) (?:its|the) (?:importance|significance)", r"reflects broader",
                 r"symboli[sz]ing (?:its|the)", r"contributing to the", r"setting the stage for",
                 r"(?:marking|shaping) the", r"(?:represents?|marks?) a shift", r"key turning point",
                 r"evolving landscape", r"focal point", r"indelible mark", r"deeply rooted",
                 r"distinction (?:matters|is important) because")),
    Sign("WP2.1b", "debates más amplios / broader debates",
         es=_alt(r"debates? más amplios?", r"particip\w+ en (?:los |el )?debates? públicos?", r"en el debate (?:público|sobre)"),
         en=_alt(r"broader debates?", r"participated in public discussions?", r"public discussions?")),
    Sign("WP2.2", "notoriedad enlatada / canned notability",
         es=_alt(r"cobertura independiente", r"medios (?:locales|regionales|nacionales|internacionales|especializados)",
                 r"publicaciones (?:del sector|especializadas)", r"(?:citad|destacad|reseñad|entrevistad)[oa]s? en",
                 r"escrito por un (?:gran )?experto", r"presencia activa en (?:las )?redes sociales"),
         en=_alt(r"independent coverage", r"(?:local|regional|national|international) media outlets",
                 r"(?:music|business|tech) outlets", r"trade publications", r"(?:cited|featured|profiled) in",
                 r"written by a leading expert", r"active social media presence")),
    Sign("WP2.3", "identificación por fuentes primarias / identification by primary sources",
         es=_alt(r"(?:bases de datos|registros|listados|fichas|documentos|archivos) (?:identifican|listan|describen|recogen) a",
                 r"fue identificad\w+ por", r"figura en (?:el|la|los|las) (?:registro|listado|base)",
                 r"su perfil profesional (?:indica|recoge|menciona)"),
         en=_alt(r"(?:databases|records|listings|filings|materials) (?:identify|list|describe)", r"was identified by",
                 r"is listed in", r"(?:his|her|their) professional profile lists")),
    Sign("WP2.4", "análisis superficial con gerundio / superficial -ing analysis",
         es=r",\s+(?:destacando|subrayando|resaltando|enfatizando|garantizando|asegurando|reflejando|simbolizando|"
            r"contribuyendo a|fomentando|cultivando|abarcando|potenciando|realzando|aportando)\b|"
            + _alt(r"valios[oa]s (?:perspectivas|ideas|aportaciones|conclusiones)", r"(?:se alinea|alinearse|resuena) con"),
         en=r",\s+(?:highlighting|underscoring|emphasi[sz]ing|ensuring|reflecting|symboli[sz]ing|contributing to|"
            r"cultivating|fostering|encompassing|enhancing|showcasing)\b|"
            + _alt(r"valuable insights", r"aligns? with", r"resonates? with")),
    Sign("WP2.5", "relación vaga / vague connection",
         es=_alt(r"en relación (?:con|a)", r"en conexión con", r"vinculad[oa]s? (?:a|con)", r"asociad[oa]s? (?:a|con)",
                 r"en asociación con", r"relacionad[oa]s? con"),
         en=_alt(r"in connection (?:with|to)", r"connected (?:with|to)", r"in association with", r"associated with")),
    Sign("WP2.6", "atribución vaga / vague attribution",
         es=_alt(r"los expertos (?:señalan|afirman|coinciden|sostienen|creen)", r"según (?:informes|fuentes) del sector",
                 r"diversas fuentes", r"varias (?:fuentes|publicaciones)", r"algunos críticos", r"los observadores",
                 r"muchos (?:consideran|creen|opinan)", r"estudios (?:muestran|demuestran)")
            + r"|\b(?:tales como|como por ejemplo) [^,.;:\n]{1,30}, (?!y\b)[^,.;:\n]{1,30},? y ",
         en=_alt(r"experts (?:argue|say|agree|believe)", r"industry reports", r"observers have (?:cited|noted)",
                 r"some critics(?: argue)?", r"several (?:sources|publications)", r"studies show")
            + r"|\bsuch as [^,.;:\n]{1,30}, (?!and\b)[^,.;:\n]{1,30},? and "),
    Sign("WP2.7", "retos y perspectivas / challenges and outlook",
         es=_alt(r"a pesar de (?:los|estos|sus) (?:desafíos|retos|problemas)",
                 r"se enfrenta a (?:varios|numerosos|diversos) (?:desafíos|retos)", r"retos y perspectivas",
                 r"perspectivas de futuro", r"desafíos y legado"),
         en=_alt(r"despite (?:these|its|the) challenges", r"faces several challenges", r"challenges and legacy",
                 r"future outlook")),
    Sign("WP2.8", "sección de premios / awards section",
         es=r"^#{1,6}\s+(?:premios(?: y reconocimientos)?|reconocimientos?)\s*$",
         en=r"^#{1,6}\s+(?:awards(?: and recognition)?|recognition)\s*$", scope="headings"),
    # 3. Language and grammar
    Sign("WP3.1", "vocabulario de IA / AI vocabulary",
         es=_alt(r"crucial(?:es)?", r"fundamental(?:es)?",
                 r"(?:papel|factor|punto|elemento|aspecto|momento|pieza|tema|idea|reto)(?:es|s)? clave",
                 r"profundiz\w+", r"panorama", r"entramado", r"testimonio", r"subray\w+", r"valios[oa]s?",
                 r"meticulos\w+", r"multifacétic\w+", r"potenci(?:ar|a|an|ando|ado)", r"aprovech\w+", r"prioriz\w+",
                 r"sinergias?", r"en definitiva", r"cabe destacar", r"robust[oa]s?", r"vibrantes?", r"intrincad\w+",
                 r"entresijos", r"foment\w+", r"realz\w+", r"resalt\w+", r"destac(?:ar|a|an|ando|ado)", r"enfatiz\w+",
                 r"desafíos?", r"retos?", r"fiables?", r"confiables?", r"práctic[oa]s?", r"discretamente",
                 r"silenciosamente", r"universalmente", r"empíric\w+", r"correlacion\w+", r"causal(?:es)?",
                 r"(?:lo que|eso|esto) importa", r"ecosistema", r"adentrarse", r"sumergirse", r"tapiz",
                 r"de forma constante", r"constantemente", r"más clar[oa]s?"),
         en=_alt(r"align(?:s|ed)? with", r"bolster(?:ed|s)?", r"crucial", r"deep dive", r"delv(?:e|es|ing)",
                 r"emphasi[sz]ing", r"enduring", r"enhanc(?:e|es|ed|ing)", r"foster(?:s|ed|ing)?", r"garner(?:ed|s)?",
                 r"highlight(?:s|ed|ing)?", r"interplay", r"intricate", r"intricacies", r"landscape",
                 r"meticulous(?:ly)?", r"pivotal", r"robust", r"showcas(?:e|es|ed|ing)", r"tapestry", r"testament",
                 r"underscor(?:e|es|ed|ing)", r"valuable", r"vibrant", r"challenges?", r"clearer", r"dependable",
                 r"echoed", r"leverag(?:e|es|ed|ing)", r"matters", r"multifaceted", r"practical",
                 r"prioriti[sz](?:e|es|ed|ing)", r"quietly", r"steady", r"universally", r"causal", r"empirical",
                 r"correlat(?:e|es|ed|ing)", r"key (?:role|factor|moment|point|takeaway|aspect|element|insight)s?",
                 r"ecosystem")),
    Sign("WP3.1b", "conector al empezar frase / sentence-initial connector",
         es=r"(?:^|[.!?]\s+)(?:Además|Asimismo|Por otro lado|Por otra parte),",
         en=r"(?:^|[.!?]\s+)(?:Additionally|Moreover|Furthermore),", flags=re.M),
    Sign("WP3.2", "evitar el verbo ser / copula avoidance",
         es=_alt(r"sirve(?:n)? como", r"se erige(?:n)? como", r"funciona(?:n)? como", r"actúa(?:n)? como",
                 r"opera(?:n)? como", r"hace(?:n)? las veces de", r"representa(?:n)? (?:un|una|el|la)",
                 r"cuenta(?:n)? con", r"presume(?:n)? de", r"ofrece(?:n)?", r"dispone(?:n)? de",
                 r"comenzó su (?:carrera|andadura) como"),
         en=_alt(r"serves as", r"stands as", r"functions as", r"operates as", r"acts as", r"represents an?",
                 r"boasts?", r"features an?", r"maintains an?", r"offers?", r"began (?:his|her|its|their) career as",
                 r"ventured into")),
    Sign("WP3.3", "paralelismo negativo / negative parallelism",
         es=r"\bno solo\b[^.]{0,80}\bsino\b|\bno (?:es|son)\b[^.,;]{1,50},\s*(?:es|son)\b|"
            r"\bno\s+\w+,\s*no\s+\w+,\s*(?:solo|sólo)\b|\ben (?:lugar|vez) de\b",
         en=r"\bnot (?:just|only|merely)\b[^.]{0,80}\bbut\b|\bit'?s not\b[^.]{0,50},\s*it'?s\b|"
            r"\bisn'?t (?:just|about)\b|\bno\s+\w+,\s*no\s+\w+,\s*just\b|\brather than\b"),
    Sign("WP3.4", "título tratado como entidad / title as an entity",
         es=_alt(r"se refiere(?:n)? a", r"(?:es|son) (?:la|una) (?:lista|recopilación|relación) (?:cronológica )?de"),
         en=_alt(r"refers to", r"is (?:the|a) (?:chronological )?(?:list|compilation) of")),
    Sign("WP3.5", "regla de tres / rule of three",
         es=r"\b[A-ZÁÉÍÓÚa-záéíóúüñ][a-záéíóúüñ]{3,},\s+[a-záéíóúüñ]{4,},?\s+(?:y|o|e|u)\s+[a-záéíóúüñ]{4,}\b|"
            r"\b\w+ar\b[^,.\n]{2,28},\s+\w+[^,.\n]{2,28},\s+(?:y\s+)?\w+[^,.\n]{2,28}[.,]",
         en=r"\b[A-Za-z][a-z]{3,},\s+[a-z]{4,},?\s+(?:and|or)\s+[a-z]{4,}\b", flags=re.M),
    # 5. Communication intended for the user
    Sign("WP5.1", "fórmula de chatbot / collaborative communication",
         es=_alt(r"espero que (?:te|os|le) (?:sirva|ayude)", r"¡(?:claro|por supuesto|desde luego)!", r"¿quieres que",
                 r"¿te gustaría", r"no dudes en", r"avísame", r"¿hay algo más", r"un desglose más detallado",
                 r"estaré encantad\w+ de", r"tienes toda la razón",
                 r"(?:revisa|comprueba|verifica)[^.\n]{0,40}antes de (?:publicar|enviar)",
                 r"aquí tienes (?:un|una) (?:artículo|texto|versión|borrador)"),
         en=_alt(r"i hope this helps", r"of course!", r"certainly!", r"you'?re absolutely right", r"would you like",
                 r"is there anything else", r"let me know", r"more detailed breakdown", r"feel free to",
                 r"happy to help", r"great question", r"a wikipedia-style article",
                 r"(?:check|verify|confirm)[^.\n]{0,40}before (?:publishing|publication|submitting)")),
    Sign("WP5.2", "aviso de cobertura / hedging disclaimer",
         es=_alt(r"aunque los detalles (?:específicos )?son (?:escasos|limitados)",
                 r"no (?:está|están) (?:ampliamente|públicamente) (?:documentad|disponible|publicad)\w*",
                 r"en las fuentes (?:disponibles|proporcionadas)", r"en los resultados de (?:la )?búsqueda",
                 r"según la información disponible", r"con la información disponible", r"no establece por sí sol[oa]",
                 r"debería(?:n)? (?:tratarse|presentarse) como", r"es importante (?:señalar|tener en cuenta|destacar)",
                 r"(?:cabe|conviene) señalar", r"no (?:es|son) públic\w+", r"mantiene un perfil bajo",
                 r"no debe(?:n)? confundirse con", r"a continuación (?:se ofrece|tienes) un resumen detallado",
                 r"consulta (?:a|con) un profesional", r"no hay mucha información"),
         en=_alt(r"while specific details are (?:limited|scarce)", r"not widely (?:available|documented|disclosed)",
                 r"in the (?:provided|available) (?:sources|search results)", r"based on (?:the )?available information",
                 r"does not by itself establish", r"should be (?:treated|presented) as", r"it'?s (?:important|worth) (?:to note|noting)",
                 r"it should be noted", r"not publicly available", r"maintains a low profile",
                 r"keeps (?:personal|private) details", r"should not be confused with", r"below is a detailed overview",
                 r"consult (?:a|your) (?:professional|doctor|lawyer)")),
    Sign("WP5.3", "fecha de corte / knowledge cutoff",
         es=_alt(r"hasta mi última actualización", r"según mis datos de entrenamiento", r"mi fecha de corte",
                 r"mi conocimiento llega hasta"),
         en=_alt(r"as of my last (?:training|knowledge) update", r"up to my last training(?: update)?",
                 r"my knowledge cutoff", r"as of my training")),
    Sign("WP5.4", "rechazo de chatbot / prompt refusal",
         es=_alt(r"como (?:un )?(?:modelo de lenguaje|asistente de ia|ia|inteligencia artificial)",
                 r"lo siento,? (?:pero )?no puedo", r"no puedo (?:ofrecer|dar|proporcionar)[^.\n]{0,40}pero puedo"),
         en=_alt(r"as an ai(?: language model)?", r"as a large language model", r"i'?m sorry,? (?:but )?i can'?t",
                 r"i cannot (?:offer|provide|give)[^.\n]{0,40}but i can")),
    Sign("WP5.5", "plantilla a medio rellenar / placeholder",
         es=r"\[(?:Tu|Su|Añade|Insertar|Inserta)\b[^\]\n]{0,40}\](?![(:])|\[[A-ZÁÉÍÓÚ][\w ]{1,40}\](?![(:])|\b\d{4}-(?:xx|XX)-(?:xx|XX)\b|"
            r"\b\d{4}-\d{2}-(?:xx|XX)\b|\bINSERT_[A-Z_]+|\bPASTE_[A-Z_]+|\bSOURCE_PUBLISHER\b|\bexample\.com/\w|"
            r"\(\s*[Aa]ñade[^)\n]{0,40}aquí\s*\)|\b[Ll]orem ipsum\b|\bTODO\b|\bTBD\b|\b[Pp]or definir\b",
         en=r"\[(?:Your|Insert|Add)\b[^\]\n]{0,40}\](?![(:])|\[[A-Z][\w ]{1,40}\](?![(:])|\b\d{4}-(?:xx|XX)-(?:xx|XX)\b|"
            r"\b\d{4}-\d{2}-(?:xx|XX)\b|\bINSERT_[A-Z_]+|\bPASTE_[A-Z_]+|\bSOURCE_PUBLISHER\b|\bexample\.com/\w|"
            r"\(\s*[Aa]dd[^)\n]{0,40}here\s*\)|\b[Aa]dd if available\b|\b[Ll]orem ipsum\b|\bTODO\b|\bTBD\b",
         flags=re.M),
    # 6. Markup
    Sign("WP6.1", "marcado ajeno / foreign markup",
         es=r"^\s*(?:-{3,}|\*{3,}|_{3,}|\* \* \*)\s*$|\{\{\s*cite|\[\[[^\]]+\]\]|''[^'\n]+''|<ref\b|```wikitext|^=+[^=\n]+=+\s*$",
         en=r"^\s*(?:-{3,}|\*{3,}|_{3,}|\* \* \*)\s*$|\{\{\s*cite|\[\[[^\]]+\]\]|''[^'\n]+''|<ref\b|```wikitext|^=+[^=\n]+=+\s*$",
         scope="raw", kinds=(KIND_MDX,), flags=re.I | re.M),
    Sign("WP6.2", "estructura interna expuesta / exposed internal data",
         es=r"contentReference|oaicite|\bturn\d+(?:search|view|news|file|image)\d*|citeturn|【\d+[†:]|\d+†|sandbox:/mnt/|"
            r"\bfilecite\b|grok_card|attached_file",
         en=r"contentReference|oaicite|\bturn\d+(?:search|view|news|file|image)\d*|citeturn|【\d+[†:]|\d+†|sandbox:/mnt/|"
            r"\bfilecite\b|grok_card|attached_file", scope="raw"),
    # 7. Citations
    Sign("WP7.1", "parámetro de seguimiento de un asistente / tracking parameter",
         es=r"\butm_[a-z]+=|referrer=grok\.com", en=r"\butm_[a-z]+=|referrer=grok\.com", scope="raw"),
    Sign("WP7.2", "nota al pie de chatbot / chatbot footnote",
         es=r"↩|\bCite error\b|\bError de cita\b", en=r"↩|\bCite error\b", scope="raw"),
    Sign("WP7.4", "plantilla de cita o fecha de acceso / citation template or access date",
         es=r"\baccess-?date\s*=|\{\{\s*cita|fecha de acceso|\bconsultado el \d", en=r"\baccess-?date\s*=|\{\{\s*cite",
         scope="raw"),
    # 8. Miscellaneous
    Sign("WP8.1", "raya como coma / em dash",
         es=r"\w\s?—\s?\w|\w\s–\s\w", en=r"\w\s?—\s?\w|\w\s–\s\w"),
    Sign("WP8.3", "variación elegante del glosario / elegant variation of a glossary term",
         es=_alt(r"instancias?", r"particion(?:es)?(?! de red)", r"partición(?! de red)", r"cluster(?:s)?",
                 r"fragmentos? de datos"),
         en=_alt(r"instances?", r"(?<!network )partitions?", r"clúster(?:es)?")),
    Sign("WP8.6", "resumen o conclusión / summary or conclusion",
         es=_alt(r"en resumen", r"en conclusión", r"para concluir", r"en suma", r"en general,")
            + r"|^#{1,6}\s+conclusi(?:ón|ones)\s*:?\s*$",
         en=_alt(r"in summary", r"in conclusion", r"to sum up", r"to summari[sz]e", r"overall,")
            + r"|^#{1,6}\s+conclusions?\s*:?\s*$"),
    Sign("WP8.7", "tono promocional / promotional tone",
         es=_alt(r"presume(?:n)? de", r"vibrantes?", r"ric[oa]s? en", r"profund[oa]s?", r"realzando", r"exhibiendo",
                 r"ejemplifica\w*", r"compromiso con", r"belleza natural", r"enclavad\w+", r"en el corazón de",
                 r"innovador\w*", r"revolucionari\w+", r"de renombre", r"amplia gama",
                 r"gran variedad de", r"sin fricci[oó]n", r"sin fisuras", r"sin esfuerzo", r"de vanguardia",
                 r"líder (?:del|en el) (?:sector|mercado)", r"potentes?", r"poderos\w+",
                 r"increíbles?", r"impresionantes?", r"asombros\w+", r"excepcional(?:es)?",
                 r"en este artículo (?:veremos|exploraremos)"),
         en=_alt(r"boasts? a", r"vibrant", r"rich", r"profound", r"enhancing", r"showcasing", r"exemplif(?:y|ies)",
                 r"commitment to", r"natural beauty", r"nestled", r"in the heart of", r"groundbreaking", r"renowned",
                 r"featuring", r"diverse array", r"seamless(?:ly)?", r"cutting-edge", r"state-of-the-art",
                 r"world-class", r"game-chang\w*", r"effortless(?:ly)?", r"powerful", r"stunning", r"incredible",
                 r"amazing", r"exceptional", r"in this article,? we will explore", r"unlock(?:s|ing)? the")),
    Sign("WP8.8", "página de usuario enlatada / canned user page",
         es=r"^#{1,6}\s+(?:sobre mí|acerca de mí|mis intereses|bienvenid\w+ a|conectemos|mis contribuciones)",
         en=r"^#{1,6}\s+(?:about me|my interests|welcome to my|let'?s connect|my contributions)", scope="headings"),
    Sign("WP8.9", "plantilla de mantenimiento / maintenance template",
         es=r"\{\{[^}\n]*\}\}", en=r"\{\{[^}\n]*\}\}", scope="raw", kinds=(KIND_MDX,)),
    Sign("WP8.10", "tono de atención al cliente o nota al revisor / customer-service tone or reviewer note",
         es=_alt(r"entiendo (?:tu|su|vuestra) preocupaci\w+", r"estimad[oa] equipo", r"(?:le|te|os) escribo para",
                 r"espero que (?:este mensaje|esto) (?:te|le|os) encuentre bien",
                 r"(?:lo )?he revisado (?:con cuidado|cuidadosamente)", r"disculpa(?:s)? (?:las|cualquier) molestias?",
                 r"(?:indícamelo|avísame) y lo (?:corrijo|resuelvo)", r"refleja(?:n)? mis (?:ideas|pensamientos)",
                 r"especulaci\w+ infundada", r"trabajemos juntos", r"nota para el revisor",
                 r"gracias por (?:tu|su) revisión", r"declaro que se usó (?:la )?ia"),
         en=_alt(r"i understand your concerns?", r"dear [\w ]{1,30} team", r"i am writing to",
                 r"i (?:hope|trust) this (?:message|email) finds you well", r"carefully reviewed",
                 r"(?:apologi[sz]e|sorry) for any inconvenience", r"may have caused", r"please point them out",
                 r"reflects? my (?:own )?thoughts", r"unsubstantiated speculation", r"let'?s work together",
                 r"i urge you", r"feel free to share", r"reviewer note", r"thank you for your review",
                 r"i disclose that ai")),
    Sign("WP8.11", "resumen de edición enlatado / canned edit summary",
         es=_alt(r"mejorad[oa]s?", r"optimizad[oa]s?", r"refinad[oa]s?", r"pulid[oa]s?", r"enriquecid[oa]s?",
                 r"asegura(?:ndo|r)? (?:la )?(?:conformidad|que)", r"en cumplimiento (?:de|con)", r"cumple con",
                 r"preserv\w+", r"conserv\w+", r"evit\w+", r"con el objetivo de", r"garantiz\w+ que", r"claridad",
                 r"fluidez", r"tono neutral", r"contenido con fuentes", r"fuentes verificadas", r"resumen conciso",
                 r"he revisado", r"revisé"),
         en=_alt(r"refined", r"enhanced", r"enriched", r"streamlined", r"improved", r"in compliance with",
                 r"complies with", r"ensured? that", r"preserv\w+", r"retain\w+", r"avoid\w+", r"aim(?:ed|ing)? to",
                 r"clarity", r"flow", r"neutral tone", r"encyclopedic tone", r"verifiability", r"added sourced",
                 r"added verified", r"improved attribution", r"concise edit summary", r"i revised",
                 r"addressing reviewer feedback"),
         kinds=(KIND_COMMIT,)),
    # Structural and rhetorical rules of the atbion projects (zanabu and Dentikos).
    Sign("ON1", "coletilla final / trailing verdict",
         es=r"(?<=[a-záéíóúüñ0-9]),\s+(?:y|pero|aunque|lo que|que es lo que|y eso|y ahí|y por eso)\s+[^,.;:\n]{4,70}\.",
         en=r"(?<=[a-z0-9]),\s+(?:and|but|though|which is what|and that|and so|and this)\s+[^,.;:\n]{4,70}\."),
    Sign("ON2", "coletilla tras dos puntos o raya / tail after a colon or dash",
         es=r"[:—]\s+[^.:—\n]{4,55}\.\s*(?:\n|$)", en=r"[:—]\s+[^.:—\n]{4,55}\.\s*(?:\n|$)"),
    Sign("ON3", "encuadre «hay dos tipos» / «there are two kinds» framing",
         es=_alt(r"significan? dos cosas", r"hay dos (?:tipos|maneras|formas|cosas)", r"dos cosas (?:muy )?distintas"),
         en=_alt(r"means two things", r"there are two (?:kinds|types|ways|things)", r"two very different things")),
    Sign("ON4", "revelación por negación / negation reveal",
         es=r",\s*(?:y\s+)?no\s+(?:es\s+)?(?:el|la|los|las|un|una|cuando|porque|de|del|al|lo|por|para|en|con|a)\b|"
            r"\bno\s+(?:es|son|va|fue)\b[^.]{2,60}\bsino\b|\bno\s+\w+\s+sino\b",
         en=r",\s*(?:and\s+)?not\s+(?:the|a|an|when|because|by|of|for|in|on|to)\b|"
            r"\b(?:is|are|was)n'?t\b[^.]{2,60}\bbut\b|\bis not\b[^.]{2,60}\bbut\b|\bnot\s+\w+\s+but\b"),
    Sign("ON7", "metacomentario / meta-commentary",
         es=_alt(r"en esta (?:guía(?! (?:aprenderás|vas a))|página)", r"esta guía(?! (?:aprenderás|vas a))", r"este artículo", r"esta página (?:explica|muestra|sigue|cuenta|resume|recoge|reúne)",
                 r"lo anterior", r"el resto del artículo", r"como (?:decía|dije|abría)", r"más arriba"),
         en=_alt(r"in this (?:guide(?! you will learn)|article|post|page)", r"this (?:guide|article|post|page) (?:shows|explains|covers|follows|sums up|collects|gathers)",
                 r"the above", r"as (?:mentioned|noted|said) (?:above|earlier|before)", r"the rest of (?:this|the) (?:article|post)")),
    Sign("ON8", "pareja «Lo X es… Lo Y es…» / paired «The X is… The Y is…»",
         es=r"\bLo\s+\w+\s+es\b[^.]{0,80}\.\s*Lo\s+\w+\s+es\b",
         en=r"\bThe\s+\w+\s+(?:thing|step|part)\s+is\b[^.]{0,80}\.\s*The\s+\w+\s+(?:thing|step|part)\s+is\b"),
    Sign("ON9", "autoridad inventada en primera persona / invented first-person authority",
         es=_alt(r"yo (?:uso|prefiero|suelo)", r"en mi experiencia", r"he visto", r"que conozco por dentro",
                 r"hubiera querido", r"revisamos", r"analizamos", r"hemos visto", r"hemos revisado", r"nos hace[n]?",
                 r"sabemos que", r"creemos que", r"nos parece"),
         en=_alt(r"we(?:'ve| have)? (?:reviewed|analy[sz]ed|seen|found that|believe|think)", r"in my experience",
                 r"i(?:'ve| have) seen", r"i prefer", r"i usually")),
    Sign("ON10", "adverbio enfático / emphatic adverb",
         es=_alt(r"exactamente", r"precisamente", r"justamente", r"literalmente", r"realmente", r"verdaderamente"),
         en=_alt(r"exactly", r"precisely", r"literally", r"truly", r"genuinely", r"really")),
    Sign("ON11", "cierre sentencioso / sententious close",
         es=r"(?:y no hace falta|y ya está|y punto|nada más)\.", en=r"(?:and that'?s it|nothing more|full stop|and that'?s all)\."),
    # A system, a tool or a text does not speak: it implements a protocol, connects to a node or mentions a subject.
    Sign("ON15", "sistema que habla un protocolo / system that speaks a protocol",
         es=r"\b(?:se\s+)?habl(?:a|an|e|en)\s+(?:por\s+)?(?:JSON|TLS|HTTP|Streamable|stdio|el protocolo|un protocolo)\b|"
            r"\bhabl(?:a|an)\s+con\s+(?:la base|el clúster|el nodo|el puerto|TeselaDB|cualquiera)\b|"
            r"\bqué protocolo hablan\b",
         en=r"\b(?:speaks?|spoken)\b(?=[^.\n]{0,30}\b(?:JSON|TLS|HTTP|Streamable|stdio|protocol)\b)|"
            r"\btalks?\s+(?:to|with)\s+(?:the database|the cluster|the node|TeselaDB|any of them)\b"),
    Sign("AT1", "remate contra la competencia / competitor punchline",
         es=r"\by que (?:ninguno|ningún|nadie)\b|\b(?:ninguno|ningún|nadie) de los (?:diez|otros|demás)\b|"
            r"\b(?:ninguno|ningún|nadie)\b[^.;\n]{0,50}\b(?:documenta|contempla|lo tiene|lo hace|ofrece)\b",
         en=r"\bnone of the (?:others|rest)\b|\bno one else (?:does|documents|offers)\b"),
    Sign("AT2", "titular con vuelta retórica / headline with a twist",
         es=r"\bque se puede (?:enseñar|mostrar|explicar)\b|,\s*cada (?:uno|una) con su\b|\bque \w+mos\b[^.\n]{0,80}\by que\b",
         en=r"\bthat you can (?:teach|show|explain)\b|,\s*each with its own\b"),
    Sign("AT3", "juicio sobre el lector o el sector / judgement on the reader",
         es=_alt(r"deprisa", r"equivocad[oa]", r"mal desde el primer día", r"indefendible", r"a ojo", r"sin saberlo"),
         en=_alt(r"sloppy", r"wrong from day one", r"indefensible", r"by eye", r"without knowing it")),
    Sign("AT4", "vocabulario de plantilla / template vocabulary",
         es=_alt(r"de principio a fin", r"de forma automática", r"de un vistazo", r"sin fricci[oó]n", r"sin sorpresas",
                 r"de punta a punta", r"pensad[oa]s? para", r"existe[n]? para", r"todo lo que necesitas?",
                 r"lo que de verdad", r"de verdad"),
         en=_alt(r"from start to finish", r"end-to-end", r"at a glance", r"frictionless", r"no friction",
                 r"with no surprises", r"built for", r"designed for", r"everything you need", r"what really matters",
                 r"for real")),
    Sign("AT5", "recuento del producto / product count",
         es=r"(?<!\ben\s)\b(?:dos|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|once|doce)\s+(?:m[oó]dulos|pantallas|"
            r"funciones|funcionalidades|obligaciones|pasos|razones|motivos|ventajas|claves|beneficios|principios|"
            r"pilares|caracter[ií]sticas)\b",
         en=r"\b(?:two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\s+(?:modules|features|pillars|"
            r"principles|reasons|benefits|advantages|steps|keys)\b", scope="prose+headings"),
]

# Signs matched by code below rather than by one pattern. They are listed here so the ids are known and documented.
COMPUTED = {
    "WP4.1": "título con mayúsculas en cada palabra / title case in a heading",
    "WP4.2": "abuso de negrita / overuse of bold",
    "WP4.3": "lista con encabezado en línea / inline-header list",
    "WP4.4": "niveles de encabezado incorrectos / wrong heading levels",
    "WP4.5": "emoji en encabezados o listas / emoji",
    "WP4.6": "comillas ajenas al idioma / quotation marks of another language",
    "WP7.3": "ISBN inválido o cita de libro sin página / invalid ISBN or book citation without page",
    "WP8.2": "texto cortado / abrupt cut-off",
    "WP8.4": "cambio brusco de estilo / sudden change of style",
    "WP8.5": "página demasiado larga / extremely long page",
    "WP8.12": "frases de una longitud / sentences of one length (8-20 words)",
    "ON5": "párrafo de una sola frase corta / one short sentence as a paragraph",
    "ON6": "remate ≤7 palabras / closing beat of 7 words or fewer",
    "ON12": "sección que arranca con preámbulo / section opening with a preamble",
    "ON13": "longitud de frase uniforme / sentence length without spread",
    "ON14": "aperturas repetidas en una lista / repeated openings in a list",
}
for _id, _name in COMPUTED.items():
    SIGNS.append(Sign(_id, _name))

# Parts of the guide that are not matched in the text of a page, and why. Each one is still covered.
NOT_FLAGGED = {
    "WP7.5": "Broken external links, unresolvable DOIs and DOIs that lead elsewhere: scripts/check-external-links.mjs "
             "(npm run check:external) opens every external link and DOI; npm run check:links covers internal links.",
    "WP9.1": "Signs of human writing (plain is/has, superlatives, qualifiers, wordy constructions): the guide lists them "
             "as signs that a person wrote the text, so flagging them would reject human prose.",
    "WP9.2": "Ineffective indicators (perfect grammar, mixed register, bland or fancy prose, a lone transition word, "
             "unsourced content, odd but harmless markup): the guide says they prove nothing; the CLAUDE.md rules say the "
             "same and forbid chasing them.",
    "WP9.3": "Differences between models (ChatGPT and Grok add broader context, Gemini and Claude are concise): covered "
             "by WP2.1 and WP2.1b, which match the broader-context sentences themselves.",
    "WP9.4": "Content bias of some models: a political slant has no place in database documentation and is caught in "
             "review against the specs, since every page may only state what its specification says.",
    "WP9.5": "Permissions gaming and throwaway edits across many articles: a behaviour of accounts on Wikipedia, with "
             "no counterpart in a repository where every change is a reviewed commit.",
    "WP9.6": "Generated images (blurred backgrounds, malformed text) and fiction tells: the site uses no generated "
             "images and no fiction; the share images are drawn by scripts/blog-covers.py.",
}

# Proper nouns and product names that keep their capitals inside a heading.
PROPER = set("""TeselaDB MongoDB Raft Linux macOS Docker Compose Node.js Python Go Java Ruby Rust PHP Express FastAPI
Spring Boot Data Atlas Mongoose Beanie Redis Kubernetes Helm Prometheus OpenAPI OpenSSL Apple Silicon Group Community
Enterprise Search Queryable Encryption Kotlin Swift C C++ C# Windows Ubuntu Debian GitHub Wikipedia YCSB NVMe JSON
Extended Server-Sent Events SCRAM X.509 TLS CA HLC LSM MVCC MCP REST API SDK CLI Ana Luis Marta Pablo Sara RAG ODM ORM
Shell English Spanish MiB GiB HTTP HTTPS URI URL SHA-256 OIDC LDAP Kerberos AWS KMS Vault Azure Google Cloud BSON
YAML TOML NTP SIGKILL SIGTERM ID IDs Claude Cursor Tradius NautilusTrader Nautech Binance Spec Kit Sharpe Sortino
Calmar Kelly Donchian Hurst Parquet SQLite Cargo Clippy
TypeScript JavaScript Node Deno Bun Cloudflare Workers Seastar Cranelift LLVM SWC ScyllaDB PostgreSQL MySQL NATS
JetStream AVIF WebP WOFF2 ICU4X ICU RESP3 SigV4 SMTP STARTTLS OAuth2 JWT Argon2 BLAKE3 ELF DWARF Miri Landlock
OpenTelemetry Solid React Next VS Code Neovim Helix Zed TechEmpower Spec Kit Context7 GitHub Actions Ubuntu""".split())
SMALL = {
    "es": set("de del la el los las y o u e en con por para a al un una unos unas sin su sus que se tu tus mi como entre "
              "sobre desde hasta tras ante bajo vs".split()),
    "en": set("a an the and or nor of in on to for with by at from as vs via your its into onto over per than up out "
              "off but".split()),
}

FENCE = re.compile(r"^\s*(```|~~~)")
INLINE_CODE = re.compile(r"`[^`\n]+`")
EMOJI = re.compile("[\U0001F300-\U0001FAFF☀-➿⭐⭕\U0001F000-\U0001F2FF]")
ABBREVIATIONS = r"(?<!\bart\.)(?<!\bnúm\.)(?<!\bpág\.)(?<!\bcap\.)(?<!\bfig\.)(?<!\bej\.)(?<!\be\.g\.)(?<!\bi\.e\.)(?<!\bvs\.)(?<!\d\.)"
MIN_SENTENCES = 12
MIN_SPREAD = 8
SHORT_PARAGRAPH = 12
CLOSING_BEAT = 7
PREAMBLE = 34
LONG_PAGE = 3000
SHIFT_RATIO = 2.0
TYPICAL = (8, 20)
TYPICAL_SHARE = 0.85


@dataclass
class Text:
    raw: str
    lang: str
    kind: str
    title: str = ""
    body: str = ""  # page body without frontmatter, imports and JSX
    prose: str = ""  # body without code, with inline code collapsed
    headings: list[tuple[int, str]] = field(default_factory=list)
    paragraphs: list[str] = field(default_factory=list)
    strings: list[str] = field(default_factory=list)
    # The strings that are prose: identifiers (no space at all) left out, inline code collapsed.
    prose_strings: list[str] = field(default_factory=list)


def words(text: str) -> int:
    return len(re.findall(r"[A-Za-zÁÉÍÓÚÜÑáéíóúüñ0-9]+", text))


def sentences(text: str) -> list[str]:
    flat = re.sub(r"\s+", " ", text)
    return [s.strip() for s in re.split(rf"{ABBREVIATIONS}(?<=[.!?])\s+", flat) if words(s) > 0]


def strip_fences(text: str) -> str:
    out, fenced = [], False
    for line in text.splitlines():
        if FENCE.match(line):
            fenced = not fenced
            out.append("")
            continue
        out.append("" if fenced else line)
    return "\n".join(out)


def catalogue_strings(node: object) -> list[str]:
    if isinstance(node, str):
        return [node]
    if isinstance(node, dict):
        return [s for value in node.values() for s in catalogue_strings(value)]
    if isinstance(node, list):
        return [s for value in node for s in catalogue_strings(value)]
    return []


def prepare(raw: str, lang: str, kind: str) -> Text:
    text = Text(raw=raw, lang=lang, kind=kind)
    if kind in (KIND_CATALOGUE, KIND_DATA):
        text.strings = catalogue_strings(json.loads(raw))
        text.prose_strings = [INLINE_CODE.sub("`code`", s) for s in text.strings if re.search(r"\s", s.strip())]
        text.prose = "\n\n".join(s.replace("\n", " ") for s in text.prose_strings)
        return text
    body = raw
    if kind == KIND_MARKDOWN:
        title = re.match(r"^#\s+(.+)\n", raw)
        if title:
            text.title = title.group(1).strip()
            body = raw[title.end():]
    if kind == KIND_MDX:
        front = re.match(r"^---\n(.*?)\n---\n", raw, re.S)
        if front:
            title = re.search(r'^title:\s*"?(.*?)"?\s*$', front.group(1), re.M)
            description = re.search(r'^description:\s*"?(.*?)"?\s*$', front.group(1), re.M)
            text.title = title.group(1) if title else ""
            lead = f"- {description.group(1)}\n\n" if description else ""
            body = lead + raw[front.end():]
        body = "\n".join("" if re.match(r"^\s*(?:import|export)\s", line) else line for line in body.splitlines())
        body = re.sub(r"</?[A-Z][A-Za-z.]*[^>]*>", "", body)
    text.body = body
    prose = INLINE_CODE.sub("`code`", strip_fences(body))
    # A link's target is an address, not prose: its words («quickstart-local-cluster») say nothing about the writing.
    prose = re.sub(r"\]\([^)\s]*\)", "](link)", prose)
    text.prose = prose
    text.headings = [(len(m.group(1)), m.group(2).strip()) for m in re.finditer(r"^(#{1,6})\s+(.+)$", prose, re.M)]
    plain = [line for line in prose.splitlines() if not line.startswith("#") and not line.lstrip().startswith(("|", ">"))]
    blocks = [b.strip() for b in "\n".join(plain).split("\n\n") if b.strip()]
    text.paragraphs = [b for b in blocks if not b.startswith(("-", "*", "+", "!")) and not re.match(r"\d+\.\s", b)]
    return text


def word_scope(text: Text, scope: str) -> str:
    if scope == "headings":
        return "\n".join("#" * level + " " + heading for level, heading in text.headings)
    if scope == "raw":
        return text.raw if text.kind != KIND_MDX else text.body
    if scope == "prose+headings":
        return text.prose
    # Quotations and table pipes are data, not our prose: quotes collapse, tables read as cells.
    prose = re.sub(r"«[^»]*»", "«…»", text.prose, flags=re.S) if text.lang == "es" else text.prose
    return "\n".join(line.replace("|", " . ") for line in prose.splitlines() if not line.startswith("#"))


# A catalogue string of fewer words than this is a label («En esta página», «Ver más»), not a sentence: only the signs
# that a single word can carry apply to it.
LABEL_WORDS = 5
LABEL_SIGNS = {"WP3.1", "WP5.5", "WP6.2", "WP7.1", "WP8.1", "WP8.3", "WP8.7"}


def match_patterns(text: Text) -> list[Hit]:
    hits = []
    for sign in SIGNS:
        pattern = sign.es if text.lang == "es" else sign.en
        if not pattern or text.kind not in sign.kinds:
            continue
        if text.kind in (KIND_CATALOGUE, KIND_DATA):
            haystacks = [s for s in text.prose_strings if sign.id in LABEL_SIGNS or words(s) >= LABEL_WORDS]
        else:
            haystacks = [word_scope(text, sign.scope)]
        for haystack in haystacks:
            for m in re.finditer(pattern, haystack, sign.flags):
                hits.append(Hit(sign.id, sign.name, m.group(0).strip()[:80]))
    return hits


def title_case(text: Text) -> list[Hit]:
    hits = []
    titles = [text.title] if text.title else []
    for heading in titles + [h for _, h in text.headings]:
        clean = re.sub(r"`code`|\$\w+", "", heading)
        first = True
        for token in re.split(r"\s+", clean):
            word = token.strip("¿?¡!«»\"'(),")
            if not word:
                continue
            starts = first
            first = token.endswith((".", ":", "?"))
            if starts or word.lower() in SMALL[text.lang]:
                continue
            if word in PROPER or not word[0].isupper() or word.isupper() or any(c.isdigit() for c in word):
                continue
            if any(c.isupper() for c in word[1:]) or "." in word:
                continue
            hits.append(Hit("WP4.1", COMPUTED["WP4.1"], heading[:80]))
            break
    return hits


def bold(text: Text) -> list[Hit]:
    runs = re.findall(r"\*\*([^*\n]+)\*\*", "\n".join(line for line in text.prose.splitlines() if not line.startswith("#")))
    hits = [Hit("WP4.2", COMPUTED["WP4.2"], run[:80]) for run in runs if words(run) >= 4]
    if len(runs) > 2:
        hits.append(Hit("WP4.2", COMPUTED["WP4.2"], f"{len(runs)} bold runs on one page"))
    return hits


def inline_headers(text: Text) -> list[Hit]:
    pattern = re.compile(r"^\s*(?:[-*+]|\d+\.)\s+(?:\*\*[^*\n]+\*\*\s*[:.]|[A-ZÁÉÍÓÚÑa-záéíóúñ][^:`*\n]{0,40}:\s+\S)", re.M)
    return [Hit("WP4.3", COMPUTED["WP4.3"], m.group(0).strip()[:80]) for m in pattern.finditer(text.prose)]


def heading_levels(text: Text) -> list[Hit]:
    hits = []
    if re.search(r"^#\s+\S", strip_fences(text.body), re.M):
        hits.append(Hit("WP4.4", COMPUTED["WP4.4"], "a level 1 heading inside the page"))
    previous = 1
    for level, heading in text.headings:
        if level > previous + 1:
            hits.append(Hit("WP4.4", COMPUTED["WP4.4"], f"level {level} after level {previous}: {heading[:60]}"))
        if text.title and heading.strip().lower() == text.title.strip().lower():
            hits.append(Hit("WP4.4", COMPUTED["WP4.4"], f"repeats the title: {heading[:60]}"))
        previous = level
    lines = text.prose.splitlines()
    for index, line in enumerate(lines):
        if not line.startswith("## "):
            continue
        following = [rest for rest in lines[index + 1:] if rest.strip()]
        if following and following[0].startswith("### "):
            hits.append(Hit("WP4.4", COMPUTED["WP4.4"], f"a heading with only headings under it: {line[3:63]}"))
    return hits


def emoji(text: Text) -> list[Hit]:
    return [Hit("WP4.5", COMPUTED["WP4.5"], m.group(0)) for m in EMOJI.finditer(text.prose)]


def quotes(text: Text) -> list[Hit]:
    source = "\n".join(text.prose_strings) if text.kind in (KIND_CATALOGUE, KIND_DATA) else text.prose
    hits = [Hit("WP4.6", COMPUTED["WP4.6"], m.group(0)) for m in re.finditer(r"[“”‘’„]", source)]
    if text.lang == "es":
        hits += [Hit("WP4.6", COMPUTED["WP4.6"], m.group(0)) for m in re.finditer(r'"[^"\n]{1,80}"', source)]
    else:
        hits += [Hit("WP4.6", COMPUTED["WP4.6"], m.group(0)) for m in re.finditer(r"«[^»\n]{1,80}»", source)]
    return hits


def isbn_ok(digits: str) -> bool:
    if len(digits) == 10:
        total = sum((10 - i) * (10 if c in "Xx" else int(c)) for i, c in enumerate(digits))
        return total % 11 == 0
    if len(digits) == 13 and digits.isdigit():
        total = sum(int(c) * (1 if i % 2 == 0 else 3) for i, c in enumerate(digits))
        return total % 10 == 0
    return False


def citations(text: Text) -> list[Hit]:
    hits = []
    for paragraph in text.prose.split("\n\n"):
        for m in re.finditer(r"\bISBN(?:-1[03])?:?\s*([0-9Xx][0-9Xx -]{8,16}[0-9Xx])", paragraph):
            digits = re.sub(r"[ -]", "", m.group(1))
            if not isbn_ok(digits):
                hits.append(Hit("WP7.3", COMPUTED["WP7.3"], f"invalid ISBN {m.group(1)}"))
            elif not re.search(r"\b(?:p\.|pp\.|pág\.|págs\.|página|páginas|page|pages)\s*\d", paragraph, re.I):
                hits.append(Hit("WP7.3", COMPUTED["WP7.3"], f"book cited without a page: {m.group(1)}"))
        for m in re.finditer(r"\b10\.\d{4,9}/\S*", paragraph):
            if not re.fullmatch(r"10\.\d{4,9}/[-._;()/:A-Za-z0-9]+[A-Za-z0-9]", m.group(0).rstrip(".,)")):
                hits.append(Hit("WP7.3", COMPUTED["WP7.3"], f"malformed DOI {m.group(0)}"))
    refs = len(re.findall(r"\[\^\w+\]|\[\d+\]", text.prose))
    total = sum(len(sentences(p)) for p in text.paragraphs)
    if refs and total and refs * 2 >= total:
        hits.append(Hit("WP7.2", "nota al pie de chatbot / chatbot footnote", "a reference after nearly every sentence"))
    return hits


def cut_off(text: Text) -> list[Hit]:
    blocks = [b.strip() for b in text.prose.split("\n\n") if b.strip() and not b.strip().startswith(("#", "|", "`code`"))]
    if not blocks:
        return []
    last = blocks[-1].splitlines()[-1].strip()
    if re.search(r"[.!?:)»\"'`*]$", last) or last.startswith(("-", "*", "!", "[")) or re.match(r"\d+\.\s", last):
        return []
    return [Hit("WP8.2", COMPUTED["WP8.2"], last[-80:])]


def rhythm(text: Text) -> list[Hit]:
    hits = []
    lengths = [words(s) for p in text.paragraphs for s in sentences(p)]
    if len(lengths) >= MIN_SENTENCES:
        spread = statistics.pstdev(lengths)
        if spread <= MIN_SPREAD:
            hits.append(Hit("ON13", COMPUTED["ON13"], f"spread {spread:.1f} over {len(lengths)} sentences"))
        typical = sum(TYPICAL[0] <= n <= TYPICAL[1] for n in lengths) / len(lengths)
        if typical >= TYPICAL_SHARE:
            hits.append(Hit("WP8.12", COMPUTED["WP8.12"], f"{typical:.0%} of sentences have 8-20 words"))
        half = len(lengths) // 2
        first, second = statistics.mean(lengths[:half]), statistics.mean(lengths[half:])
        if max(first, second) / max(1, min(first, second)) >= SHIFT_RATIO:
            hits.append(Hit("WP8.4", COMPUTED["WP8.4"], f"mean sentence {first:.0f} words, then {second:.0f}"))
    total = words("\n".join(text.paragraphs))
    if total > LONG_PAGE:
        hits.append(Hit("WP8.5", COMPUTED["WP8.5"], f"{total} words"))
    return hits


def structure(text: Text) -> list[Hit]:
    hits = []
    for p in text.paragraphs:
        parts = sentences(p)
        if len(parts) == 1 and words(p) <= SHORT_PARAGRAPH:
            hits.append(Hit("ON5", COMPUTED["ON5"], p[:80]))
        if words(p) > 40 and parts and words(parts[-1]) <= CLOSING_BEAT:
            hits.append(Hit("ON6", COMPUTED["ON6"], parts[-1][:80]))
    sections: list[list] = []
    current: list | None = None
    paragraph: list[str] = []

    def flush() -> None:
        if current is not None and paragraph:
            current[1].append(" ".join(paragraph))
        paragraph.clear()

    # A section opens at a level 2 or level 3 heading: the parts of a troubleshooting entry are sections of their own.
    for line in text.prose.splitlines():
        if line.startswith(("## ", "### ")):
            flush()
            if current:
                sections.append(current)
            current = [line.lstrip("#").strip(), []]
        elif line.startswith("#") or not line.strip():
            flush()
        elif current is not None:
            paragraph.append(line.strip())
    flush()
    if current:
        sections.append(current)
    for heading, paras in sections:
        if len(paras) > 1 and not paras[0].startswith(("-", "*", "|")) and words(paras[0]) <= PREAMBLE:
            hits.append(Hit("ON12", COMPUTED["ON12"], f"[{heading}] {paras[0][:70]}"))
    return hits


def catalogue_markup(text: Text) -> list[Hit]:
    backtick = "" if text.kind == KIND_DATA else "|`"
    pattern = re.compile(r"\*\*" + backtick + r"|\[[^\]]+\]\([^)]+\)|^#{1,6}\s|```", re.M)
    return [Hit("WP6.1", "marcado ajeno / foreign markup", s[:80]) for s in text.strings if pattern.search(s)]


# ON14 compares the descriptions of one list (the guides, the posts, a section of the docs) with each other: a person
# opens them in different ways, a model opens them all with an imperative or with the same word.
MIN_LIST = 4
SAME_WORD_SHARE = 0.25
IMPERATIVE_SHARE = 1 / 3
IMPERATIVES = {
    "es": set("""añade actualiza aprende arranca busca calcula cambia cifra comprueba compara conecta configura construye
convierte copia crea da define descuenta despliega detecta divide ejecuta elige empieza envía escribe guarda haz instala
invalida lanza lee lleva mata migra monta mueve muestra programa protege prueba recibe recorre reparte responde restaura
revisa sigue sube usa valida verifica manda borra inserta agrupa junta mira vacía registra localiza consulta pon devuelve
ordena decide autentica avisa separa parte pasa saca cambia evita""".split()),
    "en": set("""add answer build calculate change check choose compare configure connect convert copy create define deploy
detect divide encrypt find follow give install invalidate keep kill launch learn make migrate move protect read receive
restore review run schedule send show spread start store take test turn upgrade upload use validate verify walk write
delete insert group bring see clear record locate query return sort decide authenticate notify separate split go put
drop avoid""".split()),
}


def first_word(text: str) -> str:
    match = re.search(r"[\w\u00C0-\u024F]+", text)
    return match.group(0).casefold() if match else ""


def repeated_openings(texts: list[str], lang: str) -> list[Hit]:
    if len(texts) < MIN_LIST:
        return []
    openers = [first_word(text) for text in texts]
    hits = []
    imperatives = [word for word in openers if word in IMPERATIVES[lang]]
    if len(imperatives) / len(texts) >= IMPERATIVE_SHARE:
        hits.append(Hit("ON14", COMPUTED["ON14"], f"{len(imperatives)} of {len(texts)} open with an imperative"))
    for word in sorted(set(openers)):
        count = openers.count(word)
        if count >= 2 and count / len(texts) > SAME_WORD_SHARE and word not in IMPERATIVES[lang]:
            hits.append(Hit("ON14", COMPUTED["ON14"], f"{count} of {len(texts)} open with «{word}»"))
    return hits


def analyse(raw: str, lang: str, kind: str = KIND_MDX) -> list[Hit]:
    if lang not in LANGS:
        raise ValueError(f"unknown language {lang}")
    text = prepare(raw, lang, kind)
    hits = match_patterns(text)
    if kind in (KIND_CATALOGUE, KIND_DATA):
        return hits + catalogue_markup(text) + quotes(text)
    if kind == KIND_COMMIT:
        return hits
    checks: list[Callable[[Text], list[Hit]]] = [
        title_case, bold, inline_headers, heading_levels, emoji, quotes, citations, cut_off, rhythm, structure,
    ]
    for check in checks:
        hits += check(text)
    return hits
