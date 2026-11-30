"""Shared test configuration: a skipped test fails the run."""

import json

import pytest

from concert.voice import shapes


@pytest.hookimpl(trylast=True)
def pytest_sessionfinish(session, exitstatus):
    """Fail the session when any test was skipped; a skip is never a pass."""
    reporter = session.config.pluginmanager.get_plugin("terminalreporter")
    if reporter is not None and reporter.stats.get("skipped"):
        reporter.write_line("skipped tests fail the run", red=True)
        session.exitstatus = pytest.ExitCode.TESTS_FAILED


@pytest.fixture(scope="session")
def prior_shapes():
    """Return the posture priors for tests that exercise planning without audio."""

    def load(singer):
        return {
            phone: {"art": target["prior"], "F": [[f] for f in target["formants"]]}
            for phone, target in shapes.targets(singer).items()
        }

    return load


@pytest.fixture
def plan_shapes(prior_shapes):
    """Write a test shape table to the plan's normal input path."""

    def write(build, singer):
        path = build / singer / "shapes.json"
        path.parent.mkdir(parents=True)
        path.write_text(json.dumps(prior_shapes(singer)))

    return write
