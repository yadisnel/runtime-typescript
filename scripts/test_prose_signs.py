"""Tests of scripts/prose_signs.py: every sign of Wikipedia's «Signs of AI writing» and of the atbion prose rules
(zanabu's detector) fires on a sample that has it, in Spanish and in English, and stays quiet on a sample written plainly.

    python3 -m unittest scripts/test_prose_signs.py
"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from prose_signs import KIND_MARKDOWN, NOT_FLAGGED, SIGNS, analyse, repeated_openings  # noqa: E402

PLAIN_ES = (
    "El nodo guarda cada colección en rangos. Cuando un rango supera 64 MiB de datos vivos se divide en dos, y el "
    "equilibrador mueve una de las mitades a otro nodo si ese nodo tiene menos carga que el primero. Puedes ver los "
    "rangos de una colección con una orden de administración.\n"
)
PLAIN_EN = (
    "The node stores each collection in ranges. When a range goes over 64 MiB of live data it splits in two, and the "
    "balancer moves one half to another node if that node carries less load than the first one. You can see the "
    "ranges of a collection with an administration command.\n"
)


def page(body: str, title: str = "Rangos") -> str:
    return f'---\ntitle: "{title}"\ndescription: "Una frase que describe la página entera sin adornos."\n---\n\n{body}'


def ids(text: str, lang: str, kind: str = "mdx") -> set[str]:
    return {hit.sign for hit in analyse(text, lang, kind)}


# (sign, language, text with the sign). Each sample is a page body.
POSITIVES = [
    ("WP2.1", "es", "La réplica desempeña un papel crucial en el clúster.\n"),
    ("WP2.1", "en", "The replica plays a pivotal role in the cluster.\n"),
    ("WP2.1b", "es", "El proyecto participó en debates más amplios sobre las bases de datos.\n"),
    ("WP2.1b", "en", "The project participated in public discussions about databases.\n"),
    ("WP2.2", "es", "El proyecto ha tenido cobertura independiente en medios nacionales.\n"),
    ("WP2.2", "en", "The project received independent coverage in national media outlets.\n"),
    ("WP2.3", "es", "Los registros identifican a TeselaDB como una base de datos documental.\n"),
    ("WP2.3", "en", "Public databases identify TeselaDB as a document database.\n"),
    ("WP2.4", "es", "El nodo guarda los datos en disco, garantizando su durabilidad.\n"),
    ("WP2.4", "en", "The node writes the data to disk, ensuring its durability.\n"),
    ("WP2.5", "es", "Los errores están asociados a la red del clúster.\n"),
    ("WP2.5", "en", "The errors are associated with the network of the cluster.\n"),
    ("WP2.6", "es", "Los expertos señalan que el reparto es más rápido.\n"),
    ("WP2.6", "en", "Experts argue that the placement is faster.\n"),
    ("WP2.6", "en", "It runs on systems such as Linux, macOS and Windows, which are all the systems it supports.\n"),
    ("WP2.6", "es", "Corre en sistemas tales como Linux, macOS y Windows, que son todos los que admite.\n"),
    ("WP2.7", "es", "A pesar de estos desafíos, el proyecto sigue adelante con su plan.\n"),
    ("WP2.7", "en", "Despite these challenges, the project keeps going with its plan.\n"),
    ("WP2.8", "es", "## Premios y reconocimientos\n\nEl proyecto ganó un premio en una feria del sector el año pasado.\n"),
    ("WP2.8", "en", "## Awards and recognition\n\nThe project won a prize at a trade fair of the sector last year.\n"),
    ("WP3.1", "es", "Esta opción permite aprovechar el disco del nodo con un panorama distinto.\n"),
    ("WP3.1", "en", "This option lets you leverage the disk of the node in a new landscape.\n"),
    ("WP3.1b", "es", "El nodo guarda los datos. Además, el nodo replica cada escritura en otros dos nodos.\n"),
    ("WP3.1b", "en", "The node stores the data. Additionally, the node replicates each write on two other nodes.\n"),
    ("WP3.2", "es", "El nodo sirve como router de las peticiones de los clientes.\n"),
    ("WP3.2", "en", "The node serves as the router of the client requests.\n"),
    ("WP3.3", "es", "El clúster no solo guarda datos, sino que también los replica.\n"),
    ("WP3.3", "en", "The cluster not only stores data but also replicates it.\n"),
    ("WP3.3", "es", "Usa la réplica en lugar de leer del líder cuando la marca cerrada te baste.\n"),
    ("WP3.3", "en", "Read from the replica rather than from the leader when the closed timestamp is enough.\n"),
    ("WP3.4", "es", "Rangos se refiere a los intervalos del espacio de claves.\n"),
    ("WP3.4", "en", "Ranges refers to the intervals of the key space.\n"),
    ("WP3.5", "es", "Es un sistema rápido, seguro y escalable para tus aplicaciones de siempre.\n"),
    ("WP3.5", "en", "It is a fast, secure and scalable system for the applications you already run.\n"),
    ("WP3.5", "es", "El nodo lee, reemplaza, modifica o borra el documento que le pides por su clave.\n"),
    ("WP3.5", "en", "Creates, lists or drops the tenants of the cluster from any node.\n"),
    ("WP4.1", "en", "## Add Nodes To The Cluster\n\nCreate a token on a node and start the binary on the new machine.\n"),
    ("WP4.1", "es", "## Añadir Nodos Al Clúster\n\nCrea un token en un nodo y arranca el binario en la máquina nueva.\n"),
    ("WP4.2", "es", "**Este paso borra todos los datos del nodo** y no se puede deshacer después.\n"),
    ("WP4.2", "en", "**This step deletes all the data of the node** and cannot be undone afterwards.\n"),
    ("WP4.3", "es", "- **Red**: el puerto de clientes solo admite conexiones con TLS.\n"),
    ("WP4.3", "en", "- Network: the client port only accepts connections over TLS.\n"),
    ("WP4.4", "es", "# Rangos\n\nEl nodo guarda cada colección en rangos que se reparten entre los nodos.\n"),
    ("WP4.4", "en", "## Ranges\n\n#### Splits\n\nA range splits when it grows past its size limit or its load limit.\n"),
    ("WP4.5", "es", "## 🚀 Arranca el nodo\n\nArranca el binario con la ruta de datos que prefieras para el nodo.\n"),
    ("WP4.5", "en", "- ✅ The node starts with TLS on every port of the machine.\n"),
    ("WP4.6", "es", "Pulsa el botón “Guardar” cuando termines de escribir la regla.\n"),
    ("WP4.6", "en", "Press the «Save» button when you finish writing the rule.\n"),
    ("WP4.6", "es", 'Pulsa el botón "Guardar" cuando termines de escribir la regla.\n'),
    ("WP4.6", "en", "Press the “Save” button when you finish writing the rule.\n"),
    ("WP5.1", "es", "Espero que te sirva esta página para arrancar tu primer nodo.\n"),
    ("WP5.1", "en", "I hope this helps you start your first node.\n"),
    ("WP5.2", "es", "Según la información disponible, el nodo usa io_uring en Linux.\n"),
    ("WP5.2", "en", "Based on available information, the node uses io_uring on Linux.\n"),
    ("WP5.2", "es", "La marca cerrada no debe confundirse con la marca de lectura de una transacción.\n"),
    ("WP5.2", "en", "The closed timestamp should not be confused with the read timestamp of a transaction.\n"),
    ("WP5.3", "es", "Hasta mi última actualización, la versión estable era la 0.1.\n"),
    ("WP5.3", "en", "As of my last knowledge update, the stable release was 0.1.\n"),
    ("WP5.4", "es", "Como modelo de lenguaje, no puedo arrancar el nodo por ti.\n"),
    ("WP5.4", "en", "As an AI language model, I cannot start the node for you.\n"),
    ("WP5.5", "es", "Escribe a [Tu nombre] para pedir acceso al clúster de pruebas.\n"),
    ("WP5.5", "en", "The release came out on 2026-XX-XX with the notes linked below.\n"),
    ("WP6.1", "es", "Esto es texto normal.\n\n---\n\nY esto sigue después de un separador que no hace falta.\n"),
    ("WP6.1", "en", "See {{cite web|url=https://teseladb.dev}} for the details of the release.\n"),
    ("WP6.2", "es", "El nodo arranca con TLS contentReference[oaicite:1] en todos los puertos.\n"),
    ("WP6.2", "en", "The node starts with TLS turn0search3 on every port.\n"),
    ("WP7.1", "es", "Lee la [guía](https://example.org/guia?utm_source=chatgpt.com) antes de empezar.\n"),
    ("WP7.1", "en", "Read the [guide](https://example.org/guide?utm_source=openai) before you start.\n"),
    ("WP7.2", "es", "El nodo replica cada escritura en otros dos nodos de la red. ↩\n"),
    ("WP7.2", "en", "The node replicates each write on two other nodes of the network. ↩\n"),
    ("WP7.3", "es", "Lo explica el libro con ISBN 978-0-13-468599-2 en su capítulo sobre réplicas.\n"),
    ("WP7.3", "en", "The book with ISBN 978-0-13-468599-2 explains it in its chapter on replicas.\n"),
    ("WP8.1", "es", "El nodo replica cada escritura — y lo hace en dos nodos más del clúster.\n"),
    ("WP8.1", "en", "The node replicates each write — and it does so on two more nodes.\n"),
    ("WP8.2", "es", "El nodo replica cada escritura en otros dos nodos y cuando el líder cae\n"),
    ("WP8.2", "en", "The node replicates each write on two other nodes and when the leader fails\n"),
    ("WP8.3", "es", "Cada instancia del clúster guarda sus particiones en el disco local de la máquina.\n"),
    ("WP8.3", "en", "Each instance of the cluster keeps its partitions on the local disk of the machine.\n"),
    ("WP8.6", "es", "En resumen, el nodo guarda los datos y los replica en otros nodos del clúster.\n"),
    ("WP8.6", "en", "In summary, the node stores the data and replicates it on other nodes of the cluster.\n"),
    ("WP8.7", "es", "TeselaDB es una base de datos innovadora en el corazón de tu plataforma.\n"),
    ("WP8.7", "en", "TeselaDB is a groundbreaking database nestled in the heart of your platform.\n"),
    ("WP8.8", "es", "## Sobre mí\n\nEscribo sobre bases de datos y sobre cómo se reparten los datos en un clúster.\n"),
    ("WP8.8", "en", "## About Me\n\nI write about databases and about how data spreads across a cluster.\n"),
    ("WP8.10", "es", "Entiendo tu preocupación sobre el contenido generado y lo he revisado con cuidado.\n"),
    ("WP8.10", "en", "I understand your concerns regarding AI-generated text and I have carefully reviewed it.\n"),
    ("ON1", "es", "El nodo replica cada escritura en otros dos nodos, y eso lo cambia todo.\n"),
    ("ON1", "en", "The node replicates each write on two other nodes, and that changes everything.\n"),
    ("ON2", "es", "El nodo replica cada escritura en dos nodos: así nada se pierde.\n"),
    ("ON2", "en", "The node replicates each write on two nodes: nothing gets lost.\n"),
    ("ON3", "es", "Hay dos tipos de réplicas en un rango, las que votan y las que aprenden.\n"),
    ("ON3", "en", "There are two kinds of replicas in a range, the voters and the learners.\n"),
    ("ON4", "es", "El rango se divide por carga, no por tamaño cuando recibe muchas escrituras.\n"),
    ("ON4", "en", "It is not a cache but a replicated store of the documents of the range.\n"),
    ("ON5", "es", "El nodo arranca.\n\nDespués crea la CA del clúster y el usuario root con su contraseña inicial.\n"),
    ("ON5", "en", "The node starts.\n\nThen it creates the cluster CA and the root user with its first password.\n"),
    ("ON6", "es", "El nodo guarda cada colección en rangos que se reparten entre los nodos del clúster, y cuando un "
     "rango supera su límite de tamaño o de carga se divide en dos y el equilibrador mueve una de las dos mitades a otro nodo. Así funciona.\n"),
    ("ON6", "en", "The node stores each collection in ranges spread across the nodes of the cluster, and when a range "
     "goes past its size or load limit it splits in two and the balancer moves one of the two halves to another node. That is how.\n"),
    ("ON7", "es", "En esta guía arrancas un nodo y te conectas a él con mongosh.\n"),
    ("ON7", "en", "In this guide you start a node and connect to it with mongosh.\n"),
    ("ON8", "es", "Lo primero es arrancar el nodo. Lo segundo es crear el usuario.\n"),
    ("ON8", "en", "The first thing is to start the node. The second thing is to create the user.\n"),
    ("ON9", "es", "Hemos visto que el nodo arranca más rápido con io_uring.\n"),
    ("ON9", "en", "We have seen that the node starts faster with io_uring.\n"),
    ("ON15", "es", "Las herramientas que hablan JSON usan Extended JSON v2.\n"),
    ("ON15", "en", "The tools that speak JSON use Extended JSON v2.\n"),
    ("ON10", "es", "El nodo arranca exactamente cuando la red está lista.\n"),
    ("ON10", "en", "The node starts exactly when the network is ready.\n"),
    ("ON11", "es", "Arranca el nodo con la ruta de datos y ya está.\n"),
    ("ON11", "en", "Start the node with the data path and that's it.\n"),
    ("ON12", "es", "## Arranque\n\nPrimero, lo básico.\n\nArranca el nodo con la ruta de datos y espera a que el log "
     "escriba la línea de listo antes de conectarte con mongosh desde otra terminal.\n"),
    ("ON12", "en", "## Start\n\nFirst, the basics.\n\nStart the node with the data path and wait for the log to write "
     "the ready line before you connect with mongosh from another terminal.\n"),
    ("AT1", "es", "El clúster se reparte solo, y que ninguno de los otros documenta.\n"),
    ("AT1", "en", "The cluster spreads on its own, and none of the others document it.\n"),
    ("AT4", "es", "Todo lo que necesitas para tu clúster, sin fricción.\n"),
    ("AT4", "en", "Everything you need for your cluster, with no friction at all.\n"),
    ("AT5", "es", "## Los cinco pilares de TeselaDB\n\nEl nodo guarda los datos y los replica en otros nodos.\n"),
    ("AT5", "en", "## The five pillars of TeselaDB\n\nThe node stores the data and replicates it on other nodes.\n"),
]

CATALOGUE_POSITIVES = [
    ("WP6.1", "es", '{"a": "Pulsa **Guardar** para seguir"}'),
    ("WP6.1", "en", '{"a": "Press `Save` to go on"}'),
    ("WP3.1", "es", '{"a": "Una opción crucial para tu clúster"}'),
    ("WP3.1", "en", '{"a": "A pivotal option for your cluster"}'),
]

COMMIT_POSITIVES = [
    ("WP8.11", "es", "docs: texto mejorado y optimizado, preservando el sentido original\n"),
    ("WP8.11", "en", "docs: refined and streamlined the text, preserving the original meaning\n"),
]

LONG_SAMPLE = {
    "es": " ".join(["El nodo guarda cada colección en rangos que se reparten entre los nodos del clúster."] * 400),
    "en": " ".join(["The node stores each collection in ranges spread across the nodes of the cluster."] * 400),
}


class SignsTest(unittest.TestCase):

    def test_a_markdown_document_opens_with_its_title(self) -> None:
        doc = "# Contrato: rutas\n\nCada ruta lleva su vista y su tema de ayuda en la consola del proyecto.\n"
        self.assertEqual([h.sign for h in analyse(doc, "es", KIND_MARKDOWN) if h.sign == "WP4.4"], [])
        twice = doc + "\n# Otra cosa\n\nUn segundo título de primer nivel dentro del mismo documento.\n"
        self.assertIn("WP4.4", [h.sign for h in analyse(twice, "es", KIND_MARKDOWN)])
        self.assertIn("WP4.4", [h.sign for h in analyse(doc, "es")])
    def test_every_sign_fires_on_its_sample_in_both_languages(self):
        for sign, lang, body in POSITIVES:
            with self.subTest(sign=sign, lang=lang):
                self.assertIn(sign, ids(page(body), lang))

    def test_an_example_after_such_as_is_not_a_list(self):
        text = "Use a key that does not grow, such as a random UUID, and create the indexes with buckets.\n"
        self.assertNotIn("WP2.6", ids(page(text), "en"))

    def test_a_network_partition_is_not_a_variant_of_range(self):
        self.assertNotIn("WP8.3", ids(page("Cada versión se prueba con particiones de red y con discos que fallan a mitad de escritura.\n"), "es"))
        self.assertNotIn("WP8.3", ids(page("Every release is tested with network partitions and with disks that fail halfway through a write.\n"), "en"))

    def test_identifiers_and_inline_code_of_data_texts_are_not_prose(self):
        data = '{"slug": "own-cluster-parameters", "text": "Con `w: \\"majority\\"` responde cuando la mayoría lo tiene"}'
        self.assertEqual(ids(data, "es", "data"), set())

    def test_renamed_and_top_level_are_not_promotion(self):
        text = "Se renombra al confirmar y conserva los valores de primer nivel del documento original.\n"
        self.assertNotIn("WP8.7", ids(page(text), "es"))

    def test_agent_product_names_are_not_title_case(self):
        self.assertNotIn("WP4.1", ids("## Conectar Claude y Cursor\n\nCada agente se conecta al servidor MCP del nodo con una clave de API propia.\n", "es"))
        self.assertNotIn("WP4.1", ids("## Connect Claude and Cursor\n\nEach agent connects to the node's MCP server with an API key of its own.\n", "en"))

    def test_a_list_of_names_is_not_a_rule_of_three(self):
        self.assertNotIn("WP3.5", ids(page("The examples use Python, Go and Java with the official drivers of each language.\n"), "en"))

    def test_a_link_target_is_not_prose(self):
        text = "- [Inicio rápido con un clúster local](/docs/get-started/quickstart-local-cluster), con tres nodos en tu máquina.\n"
        self.assertNotIn("WP8.3", ids(page(text), "es"))

    def test_an_empty_table_cell_is_not_an_em_dash(self):
        table = "| Opción | Por defecto |\n| ------ | ----------- |\n| `--join` | — |\n\nLa opción `--join` no tiene valor por defecto en ningún nodo del clúster.\n"
        self.assertNotIn("WP8.1", ids(page(table), "es"))

    def test_a_link_is_not_a_placeholder(self):
        link = "- [Supervivencia ante fallos](/docs/deploy/survival-goals), con los fallos que aguanta cada despliegue.\n"
        self.assertNotIn("WP5.5", ids(page(link), "es"))

    def test_plain_prose_has_no_sign(self):
        self.assertEqual(ids(page(PLAIN_ES), "es"), set())
        self.assertEqual(ids(page(PLAIN_EN, "Ranges"), "en"), set())

    def test_catalogue_strings_are_checked_for_words_and_for_markup(self):
        for sign, lang, text in CATALOGUE_POSITIVES:
            with self.subTest(sign=sign, lang=lang):
                self.assertIn(sign, ids(text, lang, "catalogue"))
        self.assertEqual(ids('{"a": "Guarda los datos del nodo"}', "es", "catalogue"), set())
        self.assertEqual(ids('{"toc": "En esta página"}', "es", "catalogue"), set())
        self.assertIn("ON7", ids('{"a": "En esta página verás cómo arrancar el nodo"}', "es", "catalogue"))
        # Data texts of the generated reference mark code with backticks, which the site renders as inline code.
        self.assertEqual(ids('{"a": "Usa `teseladb dev` para probar"}', "es", "data"), set())
        self.assertIn("WP6.1", ids('{"a": "Usa **teseladb dev** para probar"}', "es", "data"))

    def test_commit_messages_are_checked_for_edit_summary_signs(self):
        for sign, lang, text in COMMIT_POSITIVES:
            with self.subTest(sign=sign, lang=lang):
                self.assertIn(sign, ids(text, lang, "commit"))
        self.assertEqual(ids("docs: el nodo replica cada escritura en dos nodos\n", "es", "commit"), set())

    def test_code_is_not_prose(self):
        body = "Arranca el nodo con la ruta de datos que quieras en la máquina:\n\n```sh\n# — crucial, sin fricción\n```\n"
        self.assertNotIn("WP3.1", ids(page(body), "es"))
        self.assertNotIn("WP8.1", ids(page("Usa `a — b` como separador entre los dos valores del campo.\n"), "es"))

    def test_isbn_with_a_good_checksum_and_a_page_passes(self):
        good = "El libro con ISBN 978-0-13-468599-1 lo explica en la página 42 de su capítulo de réplicas.\n"
        self.assertNotIn("WP7.3", ids(page(good), "es"))

    def test_sentences_of_one_length_are_flagged(self):
        flat = "\n\n".join(["El nodo guarda los datos en disco. El líder propone cada escritura."] * 8) + "\n"
        self.assertIn("ON13", ids(page(flat), "es"))

    def test_a_very_long_page_is_flagged(self):
        for lang, text in LONG_SAMPLE.items():
            with self.subTest(lang=lang):
                self.assertIn("WP8.5", ids(page(text + "\n"), lang))

    def test_descriptions_of_a_list_that_open_the_same_way_are_flagged(self):
        imperative = {
            "es": ["Construye una API de pedidos.", "Da a un agente acceso de lectura.", "Reparte un contador muy escrito.",
                   "Descuenta el stock en una transacción.", "Recibe un aviso por cada pedido pagado."],
            "en": ["Build an orders API.", "Give an agent read access.", "Spread a busy counter.",
                   "Take the stock in one transaction.", "Receive a notice for each paid order."],
        }
        for lang, texts in imperative.items():
            with self.subTest(lang=lang):
                hits = repeated_openings(texts, lang)
                self.assertEqual({hit.sign for hit in hits}, {"ON14"})
        same_word = ["Cómo crear un índice.", "Cómo borrar un nodo.", "Un clúster de tres nodos.", "Qué es un rango."]
        self.assertEqual({hit.sign for hit in repeated_openings(same_word, "es")}, {"ON14"})

    def test_the_imperatives_of_both_languages_cover_the_same_verbs(self):
        pairs = [("manda", "send"), ("borra", "delete"), ("inserta", "insert"), ("agrupa", "group"), ("junta", "bring"),
                 ("mira", "see"), ("registra", "record"), ("consulta", "query"), ("devuelve", "return"),
                 ("ordena", "sort"), ("decide", "decide"), ("autentica", "authenticate"), ("configura", "configure")]
        for es, en in pairs:
            with self.subTest(verb=es):
                self.assertEqual(len(repeated_openings([f"{es.capitalize()} algo."] * 4, "es")) > 0, True)
                self.assertEqual(len(repeated_openings([f"{en.capitalize()} something."] * 4, "en")) > 0, True)
                self.assertIn("imperative", repeated_openings([f"{es.capitalize()} algo."] * 4, "es")[0].excerpt)
                self.assertIn("imperative", repeated_openings([f"{en.capitalize()} something."] * 4, "en")[0].excerpt)

    def test_people_who_talk_are_not_a_personified_system(self):
        for lang, text in (("es", "Antes de hablar con el agente, pide la lista de herramientas.\n"),
                           ("en", "Before talking to the agent, ask for the list of tools.\n")):
            self.assertNotIn("ON15", [hit.sign for hit in analyse(text, lang)], text)

    def test_descriptions_that_open_in_different_ways_are_not_flagged(self):
        varied = {
            "es": ["En esta guía aprenderás a montar una API de pedidos.", "¿Tu agente necesita leer tus datos sin tocarlos?",
                   "Un contador que recibe miles de escrituras por segundo se convierte en un punto caliente.",
                   "Te mostramos cómo descontar el stock sin vender dos veces la misma unidad."],
            "en": ["In this guide you will learn to build an orders API.", "Does your agent need to read your data without touching it?",
                   "A counter that takes thousands of writes a second becomes a hot spot.",
                   "We show you how to take the stock without selling the same unit twice."],
        }
        for lang, texts in varied.items():
            with self.subTest(lang=lang):
                self.assertEqual(repeated_openings(texts, lang), [])
        self.assertEqual(repeated_openings(["Construye una API.", "Crea un índice."], "es"), [])

    def test_a_guide_description_may_open_with_what_you_will_learn(self):
        self.assertNotIn("ON7", ids(page("En esta guía aprenderás a montar una API de pedidos con Express y TeselaDB.\n"), "es"))
        self.assertNotIn("ON7", ids(page("In this guide you will learn to build an orders API with Express and TeselaDB.\n"), "en"))
        self.assertIn("ON7", ids(page("Esta guía explica cómo montar una API de pedidos con Express y TeselaDB.\n"), "es"))

    def test_a_sudden_change_of_style_is_flagged(self):
        short = " ".join(["El nodo arranca."] * 15)
        long = " ".join(
            ["El nodo guarda cada colección en rangos que se reparten entre los nodos del clúster según su carga."] * 15
        )
        self.assertIn("WP8.4", ids(page(f"{short}\n\n{long}\n"), "es"))

    def test_every_section_of_the_guide_is_either_a_sign_or_documented_as_not_flagged(self):
        covered = {sign.id for sign in SIGNS} | set(NOT_FLAGGED)
        guide = {
            "WP2.1", "WP2.1b", "WP2.2", "WP2.3", "WP2.4", "WP2.5", "WP2.6", "WP2.7", "WP2.8",
            "WP3.1", "WP3.1b", "WP3.2", "WP3.3", "WP3.4", "WP3.5",
            "WP4.1", "WP4.2", "WP4.3", "WP4.4", "WP4.5", "WP4.6",
            "WP5.1", "WP5.2", "WP5.3", "WP5.4", "WP5.5",
            "WP6.1", "WP6.2", "WP7.1", "WP7.2", "WP7.3", "WP7.4", "WP7.5",
            "WP8.1", "WP8.2", "WP8.3", "WP8.4", "WP8.5", "WP8.6", "WP8.7", "WP8.8", "WP8.9", "WP8.10", "WP8.11",
            "WP8.12", "WP9.1", "WP9.2", "WP9.3", "WP9.4", "WP9.5", "WP9.6",
        }
        self.assertEqual(guide - covered, set())


if __name__ == "__main__":
    unittest.main()
