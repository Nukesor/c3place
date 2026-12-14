export PC_NO_SERVER := "true"

up:
    process-compose up

pre-commit:
    # Backend format + lint
    just -f backend/justfile -d backend format
    just -f backend/justfile -d backend check
    just -f backend/justfile -d backend test
    # Frontend format + lint
    just -f frontend/justfile -d frontend format
    just -f frontend/justfile -d frontend check
