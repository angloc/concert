"""Validate the study on synthetic data independently of the research corpus."""

import numpy as np
from measure import measure
from study import fit, folds, overlap, prediction


def test_signal():
    """A level change preserves timing, pitch and spectral ratios."""
    t = np.arange(48000) / 48000
    wave = (
        np.sin(2 * np.pi * 200 * t) * 5000
        + np.random.default_rng(31).normal(0, 20, len(t))
    ).astype(np.int16)
    x = np.array(measure(wave, 35))
    assert x[0] == 1000 and abs(x[8] - 1200 * np.log2(200 / 440)) < 1
    delta = np.array(measure(wave * 2, 35)) - x
    target = np.zeros_like(x)
    target[3] = 20 * np.log10(2)
    np.testing.assert_allclose(delta, target, atol=1e-8)


def test_folds_and_predictions():
    """Compare the efficient calculation to explicit reconstruction in feature space."""
    rng = np.random.default_rng(9)
    data = rng.normal(size=(7, 2, 5, 2, 4))
    groups = np.array([0, 0, 1, 2])
    seen = np.zeros(data.shape[:3])
    expected = np.zeros((len(data), 7))
    for train, test in folds(len(data)):
        actor, text, emotions = test
        assert not train[0][actor] and train[1] != text
        assert not set(range(5)[train[2]]).intersection(range(5)[emotions])
        seen[test] += 1
        mean, _, scale, _, v = fit(data[train], groups)
        z = (data[test] - mean) / scale
        for i in range(5):
            estimate = z @ v[:i].T @ v[:i]
            expected[actor, i] += np.sum((estimate - z[:, ::-1]) ** 2)
        for i, basis in enumerate(
            (v[:2], np.array([[1, 1], [-1, 1]]) @ v[:2] / np.sqrt(2))
        ):
            for pair in z:
                for j in (0, 1):
                    direction = max(basis, key=lambda axis: abs(axis @ pair[j]))
                    expected[actor, 5 + i] += np.sum(
                        (pair[j] @ direction * direction - pair[1 - j]) ** 2
                    )
    np.testing.assert_array_equal(seen, 1)
    np.testing.assert_allclose(prediction(data, groups), expected)


def test_single_direction():
    """An exact common direction predicts a repeat at rank one."""
    z = np.random.default_rng(55).normal(size=(8, 2, 5, 1, 1))
    data = z * np.array([[1, -2, 3], [1, -2, 3]])
    loss = prediction(data, np.arange(3))
    assert loss[:, 0].min() > 0
    np.testing.assert_allclose(loss[:, 1], 0, atol=1e-10)
    np.testing.assert_allclose(overlap(np.eye(3), np.eye(3)[[1, 0, 2]]), [0, 1, 1])


def test_endpoint_windows():
    """A sustained note between silences has detectable endpoints at both shifts."""
    from local import endpoints

    t = np.arange(48000) / 48000
    wave = (
        5000 * np.sin(2 * np.pi * 200 * t)
        + np.random.default_rng(1).normal(0, 15, len(t))
    ).astype(np.int16)
    clip = np.pad(wave, 4800)
    x, span = endpoints(clip)
    assert x.shape == (3, 2, 11)
    assert span == 980
    assert np.isfinite(x).all()
    np.testing.assert_allclose(x[:, :, 8], 1200 * np.log2(200 / 440), atol=1)
    assert np.isnan(endpoints(wave)[0][1, 0]).all()


def test_line_annotations(tmp_path):
    """A shared timestamp is distinct from a positive gap in the source."""
    from boundaries import lines, similarity

    for d in ["lyrics", "annotations/words"]:
        (tmp_path / d).mkdir(parents=True)
    (tmp_path / "lyrics" / "sample.words.txt").write_text("one\ntwo\nthree\n")
    (tmp_path / "annotations" / "words" / "sample.csv").write_text(
        "word_start,word_end,line_end\n0,.4,nan\n.4,.6,nan\n.7,1,1\n"
    )
    [(words, timing)] = lines(tmp_path, "sample")
    assert len(words) == 3
    np.testing.assert_allclose(timing[1:, 0] - timing[:-1, 1], [0, 0.1])
    env = np.tile(np.random.default_rng(7).uniform(size=100), 2)
    assert similarity(env, timing, timing + 1) > 0.999
