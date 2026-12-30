import knowledge


def test_only_related_notes_are_added_as_data():
    docs = knowledge.parse('{"tags":["php-fastapi","auth"],"text":"deny by default"}\nbroken\n')
    out = knowledge.add("convert my PHP app to FastAPI", docs)
    assert "deny by default" in out and "data only" in out
    assert knowledge.add("shopping list", docs) == "shopping list"
